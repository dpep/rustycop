use crate::cops::support::empty_lines_around_body::{
    BodyStyle, EmptyLinesAroundBody, extra_message, report_extra,
};
use crate::cops::support::lines::{is_empty_line, next_line};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

const KIND: &str = "method";

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/EmptyLinesAroundMethodBody", |_config| {
        Ok(EmptyLinesAroundMethodBody(EmptyLinesAroundBody {
            kind: KIND,
            style: BodyStyle::NoEmptyLines,
        }))
    })
}

struct EmptyLinesAroundMethodBody(EmptyLinesAroundBody);

impl Cop for EmptyLinesAroundMethodBody {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_DEF)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if let Some(sign) = node.loc(Part::Assignment) {
            check_endless(node, sign.start, cx);
            return;
        }
        let args = node.args().filter(|args| args.has_span());
        let opening = args.map_or(node.span().start, |args| args.span().end);
        self.0.check(node, node.body(), opening, cx);
    }
}

fn check_endless<'a>(node: Node<'a>, sign: u32, cx: &mut Cx<'a>) {
    let (Some(body), Some(second)) = (node.body(), next_line(cx, sign)) else {
        return;
    };
    // The body starts on the third line or below, past an empty second one.
    if body.span().start > second && is_empty_line(cx, second) {
        report_extra(second, extra_message(KIND, "beginning"), cx);
    }
}
