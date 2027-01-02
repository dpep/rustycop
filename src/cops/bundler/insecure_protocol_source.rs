//! Adapted from RuboCop's `bundler/insecure_protocol_source.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Bundler/InsecureProtocolSource", |config| {
        let allows_http = config.get("AllowHttpProtocol").is_none_or(Value::is_truthy);
        Ok(InsecureProtocolSource { allows_http })
    })
}

struct InsecureProtocolSource {
    allows_http: bool,
}

impl Cop for InsecureProtocolSource {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["source"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let source = node.first_argument();
        let Some(source) =
            source.filter(|_| node.receiver().is_none() && node.arguments().count() == 1)
        else {
            return;
        };
        let message = match source.kind() {
            Kind::Str if source.str_value() == Some("http://rubygems.org") => {
                if self.allows_http {
                    return;
                }
                "Use `https://rubygems.org` instead of `http://rubygems.org`.".to_owned()
            }
            Kind::Sym => {
                let name = source.name().unwrap_or_default();
                if !["gemcutter", "rubygems", "rubyforge"].contains(&name) {
                    return;
                }
                format!(
                    "The source `:{name}` is deprecated because HTTP requests are insecure. \
                     Please change your source to 'https://rubygems.org' if possible, \
                     or 'http://rubygems.org' if not."
                )
            }
            _ => return,
        };
        cx.offense_with_fix(source, message, |fixer, _| {
            fixer.replace(source, "'https://rubygems.org'");
        });
    }
}
