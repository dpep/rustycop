//! Methods whose answer for a name stays the same for a whole file, such as
//! rubocop-rspec's `ExampleGroups.all`, which patterns ask for every call.

use super::ir::{Callee, Expr, Name, Program};
use super::methods::Method;

/// What the method's answer depends on besides its argument: the places of what
/// modules hold, among `Program::ivars`. `None` if it may depend on more, or do
/// something.
pub(super) fn depends_on(program: &Program, method: usize) -> Option<Vec<usize>> {
    let mut reader = Reader {
        program,
        open: Vec::new(),
        globals: Vec::new(),
    };
    (program.methods[method].params.plain() == Some(1) && reader.method(method))
        .then_some(reader.globals)
}

struct Reader<'p> {
    program: &'p Program,
    open: Vec<usize>,
    globals: Vec<usize>,
}

impl Reader<'_> {
    fn method(&mut self, index: usize) -> bool {
        let method = &self.program.methods[index];
        if self.open.contains(&index) || method.params.plain().is_none() {
            return false;
        }
        self.open.push(index);
        let is_pure = self.expr(&method.body);
        self.open.pop();
        is_pure
    }

    fn expr(&mut self, expr: &Expr) -> bool {
        match expr {
            Expr::Nil
            | Expr::True
            | Expr::False
            | Expr::Int(_)
            | Expr::Sym(_)
            | Expr::Str(_)
            | Expr::Constant(_)
            | Expr::Setting(_)
            | Expr::Local(_) => true,
            Expr::Global(index, _) => {
                self.globals.push(*index);
                true
            }
            Expr::SetLocal(_, value) | Expr::Return(value) => self.expr(value),
            Expr::Seq(all) => all.iter().all(|expr| self.expr(expr)),
            Expr::If(parts) => self.expr(&parts.0) && self.expr(&parts.1) && self.expr(&parts.2),
            Expr::And(sides) | Expr::Or(sides) => self.expr(&sides.0) && self.expr(&sides.1),
            Expr::Own(Callee::Method(method), args, keywords, None, _) => {
                keywords.is_empty() && args.iter().all(|arg| self.expr(arg)) && self.method(*method)
            }
            Expr::Call(call) => {
                const PLAIN: [Method; 8] = [
                    Method::IsNil,
                    Method::Eq,
                    Method::Ne,
                    Method::Not,
                    Method::ToS,
                    Method::ToSym,
                    Method::At,
                    Method::Includes,
                ];
                matches!(call.name, Name::Method(method) if PLAIN.contains(&method))
                    && call.keywords.is_empty()
                    && call.given.is_none()
                    && self.expr(&call.receiver)
                    && call.args.iter().all(|arg| self.expr(arg))
            }
            _ => false,
        }
    }
}
