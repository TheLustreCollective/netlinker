use crate::{
    Error,
    family::{Family, Mode, lower},
    place::Place,
    text::{Ident, Names},
    user::{replied, request::Request, stem},
};
use genco::{lang::c, prelude::*};
use netlinker_build::spec::{Operation, Strict};

struct Reader {
    callback: Ident,
    tag: Ident,
    each: Ident,
    reply: Ident,
    parse: Ident,
}

struct Sent {
    tag: Ident,
    put: Ident,
    size: Ident,
}

struct Invoke {
    name: Ident,
    mode: Mode,
    request: Option<Sent>,
    reads: bool,
}

#[derive(Clone, Copy)]
pub(super) enum Read {
    Fixed,
    Sized,
}

pub(super) struct Call {
    event: Option<Ident>,
    read: Read,
    command: Ident,
    version: Ident,
    reader: Option<Reader>,
    invokes: Vec<Invoke>,
}

impl Call {
    pub(super) fn new<'r>(
        x: &Family<'_>,
        op: &Operation<Strict>,
        event: Option<&Ident>,
        read: Read,
        request: impl Fn(Mode) -> Option<&'r Request>,
    ) -> Result<Self, Error> {
        let place = || Place::Operation(op.name.clone());
        let base = format!("{}_nl_{}", lower(&x.spec().name), lower(&op.name));

        let invokes = [(Mode::Do, &op.r#do), (Mode::Dump, &op.dump)]
            .into_iter()
            .filter_map(|(mode, sub)| Some((mode, sub.as_ref()?)))
            .map(|(mode, sub)| {
                Ok(Invoke {
                    name: Ident::new(Place::Call(mode, op.name.clone()), format!("{base}_{mode}"))?,
                    mode,
                    request: request(mode).map(|x| Sent {
                        tag: x.tag().clone(),
                        put: x.put().clone(),
                        size: x.size().clone(),
                    }),
                    reads: replied(sub),
                })
            })
            .collect::<Result<Vec<_>, Error>>()?;

        let reader = match (invokes.iter().any(|x| x.reads), &op.attribute_set) {
            (true, Some(set)) => {
                let set = stem(x, set);

                Some(Reader {
                    callback: Ident::new(place(), format!("{base}_fn"))?,
                    tag: Ident::new(place(), format!("{base}_call"))?,
                    each: Ident::new(place(), format!("{base}_each"))?,
                    reply: Ident::new(place(), set.clone())?,
                    parse: Ident::new(place(), format!("{set}_parse"))?,
                })
            }
            _ => None,
        };

        Ok(Self {
            event: event.cloned(),
            read,
            command: x.commands().name(place(), &op.name)?,
            version: Ident::new(place(), format!("{}_FAMILY_VERSION", x.upper()))?,
            reader,
            invokes,
        })
    }

    pub(super) fn tag(&self) -> Option<&Ident> {
        self.reader.as_ref().map(|x| &x.tag)
    }

    fn invoke(&self, x: &Invoke) -> c::Tokens {
        let reader = self.reader.as_ref().filter(|_| x.reads);

        let target = match (reader, x.mode, &self.event) {
            (Some(r), _, _) => quote!($(&r.each), &call),
            (None, Mode::Dump, Some(event)) => quote!($event, NULL),
            (None, _, _) => quote!(NULL, NULL),
        };

        let run = match (reader, self.read) {
            (Some(_), Read::Sized) => "netlinker_run_sized",
            _ => "netlinker_run",
        };

        let flags = match (x.mode, reader, &self.event) {
            (Mode::Dump, _, _) => "NLM_F_DUMP",
            (Mode::Do, Some(_), None) => "NETLINKER_REPLY",
            (Mode::Do, None, _) | (Mode::Do, Some(_), Some(_)) => "NLM_F_ACK",
        };

        let size = match &x.request {
            Some(r) => quote!($(&r.size)(req)),
            None => quote!(0),
        };

        quote! {
            static inline int $(&x.name)(struct netlinker_sock *s, int family,$(
                if let Some(r) = &x.request => $[' ']const struct $(&r.tag) *req,)$(
                if let Some(r) = reader => $[' ']$(&r.callback) *fn, void *arg,) struct netlinker_error *e)
            {
                $(if let Some(r) = reader => struct $(&r.tag) call = { fn, arg };)
                struct nl_msg *m;
                int err = netlinker_start(s, family, $(&self.command), $(&self.version), $flags, $size, e, &m);

                if (err < 0)
                    return err;

                $(if let Some(r) = &x.request {
                    if ($(&r.put)(m, req) < 0)
                        return -EMSGSIZE;
                    $['\n']
                })
                return $run(s, $target, e);
            }
        }
    }

    pub(super) fn render(&self) -> c::Tokens {
        let reader = self.reader.as_ref().map(|r| {
            quote! {
                typedef int $(&r.callback)(const struct $(&r.reply) *x, void *arg);

                struct $(&r.tag) {
                    $(&r.callback) *fn;
                    void *arg;
                };

                static inline int $(&r.each)(struct nlmsghdr *h, void *arg)
                {
                    const struct $(&r.tag) *call = arg;
                    struct $(&r.reply) x;
                    $(if let Some(event) = &self.event {
                        $['\n']
                        if ($event(h, NULL) == 0)
                            return 0;
                    })

                    if ($(&r.parse)(h, &x) < 0)
                        return -EPROTO;

                    return call->fn(&x, call->arg);
                }
            }
        });

        quote! {
            $(if let Some(x) = reader => $x$['\n'])
            $(for x in &self.invokes join ($['\n']) => $(self.invoke(x)))
        }
    }
}

impl Names for Call {
    fn names(&self) -> impl Iterator<Item = Ident> {
        self.reader
            .iter()
            .flat_map(|r| [r.callback.clone(), r.each.clone()])
            .chain(self.invokes.iter().map(|x| x.name.clone()))
    }
}
