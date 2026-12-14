use crate::{
    Error,
    family::Family,
    place::Place,
    reply::{Fill, Sent, stem},
    text::{Ident, Names},
};
use genco::{lang::c, prelude::*};

struct Record {
    tag: Ident,
    put: Ident,
    partial: Option<Ident>,
}

type Body = Sent<Record>;

pub(crate) struct Message {
    name: Ident,
    family: Ident,
    command: Ident,
    body: Body,
}

impl Message {
    pub(super) fn new(
        x: &Family<'_>,
        op: &str,
        (family, command): (&Ident, &Ident),
        sent: Sent<Ident>,
        fill: Fill,
    ) -> Result<Self, Error> {
        let body = sent.map(|tag| Record {
            put: tag.between("", "_put"),
            partial: match fill {
                Fill::Partial => Some(tag.between("", "_put_partial")),
                Fill::Whole => None,
            },
            tag,
        });

        let suffix = match body {
            Sent::Do(_) => "_do_reply",
            Sent::Dump(_) => "_dump_reply",
            Sent::Event(_) => "_event",
        };

        Ok(Self {
            name: Ident::new(
                Place::Operation(op.to_owned()),
                format!("{}{suffix}", stem(x, op)),
            )?,
            family: family.clone(),
            command: command.clone(),
            body,
        })
    }

    fn doit(&self, record: &Record) -> c::Tokens {
        let family = &self.family;
        let command = &self.command;

        quote! {
            static inline int $(&self.name)(struct genl_info *info, const struct $(&record.tag) *x)
            {
                struct sk_buff *msg = genlmsg_new(NLMSG_DEFAULT_SIZE, GFP_KERNEL);
                void *hdr;
                int err;

                if (!msg)
                    return -ENOMEM;

                hdr = genlmsg_put_reply(msg, info, &$family, 0, $command);
                err = hdr ? $(&record.put)(msg, x) : -EMSGSIZE;

                if (err < 0) {
                    nlmsg_free(msg);

                    return err;
                }

                genlmsg_end(msg, hdr);

                return genlmsg_reply(msg, info);
            }
        }
    }

    fn dumpit(&self, record: Option<&Record>) -> c::Tokens {
        let family = &self.family;
        let command = &self.command;

        let parameter = record.map(|x| quote!(, const struct $(&x.tag) *x));
        let partial = record.and_then(|x| x.partial.as_ref());

        let put = record.map(|x| {
            let call = match partial {
                Some(partial) => quote!(first ? $partial(skb, x) : $(&x.put)(skb, x)),
                None => quote!($(&x.put)(skb, x)),
            };

            quote! {
                $['\n']
                err = $call;

                if (err < 0) {
                    genlmsg_cancel(skb, hdr);

                    return err;
                }
            }
        });

        quote! {
            static inline int $(&self.name)(struct sk_buff *skb, struct netlink_callback *cb$parameter)
            {
                $(if partial.is_some() => bool first = skb->len == 0;)
                void *hdr = genlmsg_put(skb, NETLINK_CB(cb->skb).portid, cb->nlh->nlmsg_seq, &$family, NLM_F_MULTI, $command);
                $(if record.is_some() => int err;)

                if (!hdr)
                    return -EMSGSIZE;
                $put

                genlmsg_end(skb, hdr);

                return $(match partial {
                    Some(_) => err,
                    None => 0,
                });
            }
        }
    }

    pub(crate) fn render(&self) -> c::Tokens {
        match &self.body {
            Sent::Do(record) => self.doit(record),
            Sent::Dump(record) => self.dumpit(Some(record)),
            Sent::Event(record) => self.dumpit(record.as_ref()),
        }
    }
}

impl Names for Message {
    fn names(&self) -> impl Iterator<Item = Ident> {
        [self.name.clone()].into_iter()
    }
}
