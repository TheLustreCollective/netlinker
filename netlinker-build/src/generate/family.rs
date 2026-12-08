use crate::{
    Error,
    generate::byte,
    resolve::{Kind, Resolved},
    spec::{Extension, OpFlag, Operation},
};
use proc_macro2::{Ident, Literal, TokenStream};
use quote::{format_ident, quote};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Do,
    Dump,
    Event,
    Notification,
}

struct Row<'s, X: Extension> {
    spec: &'s Operation<X>,
    mode: Mode,
    command: u8,
}

fn rows<'s, X: Extension>(family: &Resolved<'s, X>) -> Result<Vec<Row<'s, X>>, Error> {
    family
        .operations()
        .flat_map(|op| {
            let spec = op.spec;

            let modes = match op.kind() {
                Kind::Call => vec![
                    (spec.r#do.is_some(), Mode::Do, op.request),
                    (spec.dump.is_some(), Mode::Dump, op.request),
                ],
                Kind::Event => vec![(true, Mode::Event, op.reply)],
                Kind::Notification => vec![(true, Mode::Notification, op.reply)],
            };

            modes
                .into_iter()
                .filter(|(present, ..)| *present)
                .map(move |(_, mode, command)| {
                    Ok(Row {
                        spec,
                        mode,
                        command: byte(spec, command)?,
                    })
                })
        })
        .collect()
}

fn permission<X: Extension>(x: &Operation<X>) -> Ident {
    let flags = x.flags.as_deref().unwrap_or_default();

    match (
        flags.contains(&OpFlag::AdminPerm),
        flags.contains(&OpFlag::UnsAdminPerm),
    ) {
        (true, _) => format_ident!("Admin"),
        (false, true) => format_ident!("NamespaceAdmin"),
        (false, false) => format_ident!("None"),
    }
}

fn operation<X: Extension>(x: &Row<'_, X>) -> TokenStream {
    let name = &x.spec.name;
    let command = Literal::u8_unsuffixed(x.command);
    let permission = permission(x.spec);

    let kind = match x.mode {
        Mode::Do => format_ident!("Do"),
        Mode::Dump => format_ident!("Dump"),
        Mode::Event | Mode::Notification => format_ident!("Event"),
    };

    quote! {
        ::netlinker::Operation {
            name: #name,
            command: #command,
            kind: ::netlinker::OperationKind::#kind,
            permission: ::netlinker::Permission::#permission,
        }
    }
}

pub(crate) fn emit<X: Extension>(
    family: &Resolved<'_, X>,
    marker: &Ident,
) -> Result<TokenStream, Error> {
    let spec = family.spec;
    let name = &spec.name;
    let version = Literal::u8_unsuffixed(spec.version.unwrap_or(1));
    let rows = rows(family)?;

    let events: Vec<_> = rows
        .iter()
        .filter(|x| x.mode == Mode::Event)
        .map(|x| Literal::u8_unsuffixed(x.command))
        .collect();

    let events =
        (!events.is_empty()).then(|| quote!(const EVENTS: &'static [u8] = &[#(#events),*];));
    let operations = rows.iter().map(operation);

    Ok(quote! {
        impl ::netlinker::Family for #marker {
            const NAME: &'static str = #name;
            const VERSION: u8 = #version;
            #events
            const OPERATIONS: &'static [::netlinker::Operation] = &[#(#operations),*];
        }
    })
}

#[cfg(test)]
mod tests {
    use crate::{configure, spec::Spec};
    use insta::assert_snapshot;

    const SPEC: &str = r#"
name: sample
doc: A sample family.
attribute-sets:
  - name: top
    attributes:
      - { name: id, type: u32 }
operations:
  list:
    - name: get
      doc: Get.
      attribute-set: top
      do:
        reply:
          attributes: [id]
    - name: list
      doc: List.
      attribute-set: top
      dump:
        reply:
          attributes: [id]
    - name: peer
      doc: Peer.
      attribute-set: top
      flags: [uns-admin-perm]
      do:
        reply:
          attributes: [id]
      dump:
        reply:
          attributes: [id]
    - name: set
      doc: Set.
      attribute-set: top
      flags: [admin-perm]
      do:
        request:
          attributes: [id]
    - name: begin
      doc: Begin.
      event: {}
"#;

    fn family(operations: &[&str]) -> String {
        let spec: Spec = SPEC.parse().unwrap();
        let x = configure()
            .operations(operations.iter().copied())
            .generate(&spec)
            .unwrap();

        x.split("impl ::netlinker::Family for Sample ")
            .nth(1)
            .and_then(|x| x.split("\n}\n").next())
            .unwrap()
            .to_owned()
    }

    #[test]
    fn the_family_has_one_row_for_each_mode_of_each_operation() {
        assert_snapshot!(family(&["get", "list", "peer", "set"]), @r#"
        {
            const NAME: &'static str = "sample";
            const VERSION: u8 = 1;
            const EVENTS: &'static [u8] = &[5];
            const OPERATIONS: &'static [::netlinker::Operation] = &[
                ::netlinker::Operation {
                    name: "get",
                    command: 1,
                    kind: ::netlinker::OperationKind::Do,
                    permission: ::netlinker::Permission::None,
                },
                ::netlinker::Operation {
                    name: "list",
                    command: 2,
                    kind: ::netlinker::OperationKind::Dump,
                    permission: ::netlinker::Permission::None,
                },
                ::netlinker::Operation {
                    name: "peer",
                    command: 3,
                    kind: ::netlinker::OperationKind::Do,
                    permission: ::netlinker::Permission::NamespaceAdmin,
                },
                ::netlinker::Operation {
                    name: "peer",
                    command: 3,
                    kind: ::netlinker::OperationKind::Dump,
                    permission: ::netlinker::Permission::NamespaceAdmin,
                },
                ::netlinker::Operation {
                    name: "set",
                    command: 4,
                    kind: ::netlinker::OperationKind::Do,
                    permission: ::netlinker::Permission::Admin,
                },
                ::netlinker::Operation {
                    name: "begin",
                    command: 5,
                    kind: ::netlinker::OperationKind::Event,
                    permission: ::netlinker::Permission::None,
                },
            ];
        "#);
    }

    #[test]
    fn an_operation_that_the_builder_leaves_out_is_a_row() {
        assert!(family(&["get"]).contains("name: \"set\""));
    }
}
