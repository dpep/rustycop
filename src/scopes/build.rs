//! Finds every variable of a file, and what uses each assignment.
//!
//! Adapted from RuboCop's `variable_force.rb`, and `variable_table.rb` and
//! `variable.rb` beside it (MIT, Copyright (c) Bozhidar Batsov). Quirks are kept.

use super::branch::{Branch, Extent, covers, opens_scope};
use super::captures::captured_variables;
use super::{AssignmentRec, ScopeRec, Table, VariableRec};
use crate::tree::{Ast, Descendants, Kind, Node, NodeId};
use rustc_hash::{FxHashMap, FxHashSet};

pub(super) fn build(ast: &Ast) -> Table {
    let mut builder = Builder {
        ast,
        table: Table::default(),
        open: Vec::new(),
        visible: vec![NONE; ast.name_count()],
        names: None,
        has_binding: memchr::memmem::find(ast.source().text().as_bytes(), b"binding").is_some(),
    };
    if let Some(root) = ast.root() {
        // A file that is one method has two scopes with the same node.
        builder.scope(root, !opens_scope(root.kind()), |builder| {
            builder.walk(root.each_node());
        });
    }
    builder.table
}

const NONE: u32 = u32::MAX;

/// A variable's name: `Node::name_index`, or a number past those for a regexp's
/// group that nothing else in the file is named after.
type Name = u32;

struct Builder<'a> {
    ast: &'a Ast,
    table: Table,
    /// The scopes around the current node, by index, outermost first.
    open: Vec<OpenScope>,
    /// By name, the innermost variable of the open scopes.
    visible: Vec<u32>,
    /// The names of variables in the source, collected for the first regexp.
    names: Option<FxHashMap<String, Name>>,
    /// The word is in the file, so the calls need a look.
    has_binding: bool,
}

#[derive(Clone, Copy)]
struct OpenScope {
    index: u32,
    /// The outermost scope whose variables can be used here: blocks see through
    /// to what is around them, and nothing else does.
    sees_from: u32,
}

impl<'a> Builder<'a> {
    // --- the walk ---

    fn walk(&mut self, mut nodes: Descendants<'a>) {
        while let Some(node) = nodes.next() {
            if self.enter(node) {
                nodes.skip_children();
            }
        }
    }

    fn walk_children(&mut self, node: Node<'a>) {
        self.walk(node.descendants());
    }

    /// Returns whether the node's children are dealt with.
    fn enter(&mut self, node: Node<'a>) -> bool {
        use Kind::*;
        match node.kind() {
            Lvar => self.refer_by_name(node.name_index(), node),
            Lvasgn => {
                let name = node.name_index();
                self.declare_unless_visible(name, node);
                // `a = a + 1` uses the previous assignment.
                self.walk_children(node);
                self.assign(name, node);
                return true;
            }
            Arg | Optarg | Restarg | Kwarg | Kwoptarg | Kwrestarg | Blockarg | Shadowarg => {
                if node.name().is_some() {
                    self.declare(node.name_index(), node, None);
                }
            }
            OpAsgn | OrAsgn | AndAsgn => return self.operator_assignment(node),
            Masgn => {
                for side in [node.rhs(), node.lhs()].into_iter().flatten() {
                    self.walk(side.each_node());
                }
                return true;
            }
            MatchVar => self.declare_unless_visible(node.name_index(), node),
            MatchWithLvasgn => return self.regexp_match(node),
            While | Until | WhilePost | UntilPost | For => {
                self.walk_loop(node);
                return true;
            }
            Rescue => {
                let retries = |clause: Node<'a>| clause.descendants().any(|n| n.kind() == Retry);
                // With a `retry`, the whole thing is a loop.
                if node.resbody_branches().any(retries) {
                    self.walk_loop(node);
                    return true;
                }
            }
            Zsuper => {
                for variable in self.accessible() {
                    let scope = self.table.scopes[self.variable(variable).scope as usize].node;
                    let in_method = self.ast.node(scope).kind().is_any_def();
                    if in_method && self.is_argument(variable) {
                        self.refer(variable, node);
                    }
                }
            }
            Send if self.has_binding && node.name() == Some("binding") => {
                let bare = |arg: Node<'a>| arg.slots().next().is_none();
                if node.first_argument().is_none_or(bare) {
                    for variable in self.accessible() {
                        self.refer(variable, node);
                    }
                }
            }
            Block | Numblock | Itblock | Class | Sclass | Module | Def | Defs => {
                self.walk_scope(node);
                return true;
            }
            _ => {}
        }
        false
    }

    /// A block's call and a class's name run in the scope around it.
    fn walk_scope(&mut self, node: Node<'a>) {
        let outside = match node.kind() {
            Kind::Def => 0,
            Kind::Class => 1 + usize::from(node.parent_class().is_some()),
            _ => 1,
        };
        for child in node.children().take(outside) {
            self.walk(child.each_node());
        }
        self.scope(node, false, |builder| {
            for child in node.children().skip(outside) {
                builder.walk(child.each_node());
            }
        });
    }

    fn scope(&mut self, node: Node<'a>, is_top_level: bool, walk: impl FnOnce(&mut Self)) {
        let index = self.table.scopes.len() as u32;
        let sees_from = match self.open.last() {
            Some(around) if node.kind().is_any_block() => around.sees_from,
            _ => index,
        };
        self.table.scopes.push(ScopeRec {
            node: node.id(),
            is_top_level,
            variables: Vec::new(),
        });
        self.open.push(OpenScope { index, sees_from });
        walk(self);
        self.open.pop();
        for &variable in &self.table.scopes[index as usize].variables {
            let variable = &self.table.variables[variable as usize];
            self.visible[variable.name as usize] = variable.hidden;
        }
        self.table.left.push(index);
    }

    fn operator_assignment(&mut self, node: Node<'a>) -> bool {
        let (Some(target), Some(value)) = (node.lhs(), node.rhs()) else {
            return false;
        };
        if target.kind() != Kind::Lvasgn {
            return false;
        }
        let name = target.name_index();
        self.declare_unless_visible(name, target);
        // `a += a = 2` reads `a` before it evaluates the right side.
        self.refer_by_name(name, node);
        self.walk(value.each_node());
        self.assign(name, target);
        true
    }

    fn regexp_match(&mut self, node: Node<'a>) -> bool {
        let (Some(regexp), Some(value)) = (node.child(0), node.child(1)) else {
            return false;
        };
        let captured = captured_variables(regexp);
        let names: Vec<Name> = captured.iter().map(|name| self.name(name)).collect();
        for (&name, text) in names.iter().zip(&captured) {
            if self.find(name).is_none() {
                self.declare(name, node, Some(text));
            }
        }
        self.walk(value.each_node());
        self.walk(regexp.each_node());
        for name in names {
            self.assign(name, node);
        }
        true
    }

    fn name(&mut self, text: &str) -> Name {
        let ast = self.ast;
        let names = self.names.get_or_insert_with(|| {
            let nodes = ast.root().into_iter().flat_map(Node::each_node);
            let named = nodes.filter(|node| {
                matches!(node.kind(), Kind::Lvar | Kind::Lvasgn | Kind::MatchVar)
                    || Kind::ARGUMENT.contains(&node.kind())
            });
            let entry = |node: Node<'a>| Some((node.name()?.to_owned(), node.name_index()));
            named.filter_map(entry).collect()
        });
        let next = self.visible.len() as Name;
        let name = *names.entry(text.to_owned()).or_insert(next);
        if name == next {
            self.visible.push(NONE);
        }
        name
    }

    // --- loops ---

    fn walk_loop(&mut self, node: Node<'a>) {
        let children: Vec<Node<'a>> = node.children().collect();
        // What runs first goes first: the body of `begin ... end while x`, and the
        // collection of a `for`.
        let order: &[usize] = match node.kind() {
            Kind::WhilePost | Kind::UntilPost | Kind::For => &[1, 0, 2],
            _ => &[],
        };
        if order.is_empty() {
            self.walk_children(node);
        }
        for &i in order {
            if let Some(child) = children.get(i) {
                self.walk(child.each_node());
            }
        }
        self.mark_used_in_next_round(node);
    }

    /// An assignment in a loop may be read earlier in the loop, next time around.
    fn mark_used_in_next_round(&mut self, node: Node<'a>) {
        let mut read: Vec<Name> = Vec::new();
        let mut assigned: Vec<Node<'a>> = Vec::new();
        for node in node.descendants() {
            match node.kind() {
                Kind::Lvar => read.push(node.name_index()),
                Kind::Lvasgn => assigned.push(node),
                Kind::OpAsgn | Kind::OrAsgn | Kind::AndAsgn => {
                    let target = node.lhs().filter(|lhs| lhs.kind() == Kind::Lvasgn);
                    read.extend(target.map(Node::name_index));
                }
                _ => {}
            }
        }
        if assigned.is_empty() {
            return;
        }
        read.sort_unstable();
        read.dedup();
        for name in read {
            let Some(variable) = self.find(name) else {
                continue;
            };
            let same_name = |n: &&Node<'a>| n.name_index() == name;
            let assigned: Vec<Node<'a>> = assigned.iter().filter(same_name).copied().collect();
            if assigned.is_empty() {
                continue;
            }
            self.mark_variable_used_in_next_round(variable, node, &assigned);
        }
    }

    fn mark_variable_used_in_next_round(
        &mut self,
        variable: u32,
        the_loop: Node<'a>,
        assigned: &[Node<'a>],
    ) {
        let ast = self.ast;
        let assignments = &mut self.table.variables[variable as usize].assignments;
        let mut last = None;
        for (i, assignment) in assignments.iter_mut().enumerate() {
            let node = ast.node(assignment.node);
            // RuboCop compares nodes by structure, so the same code ahead of the
            // loop counts as well.
            let in_loop = node.kind() == Kind::Lvasgn
                && (the_loop.contains(node) || assigned.iter().any(|a| a.same_code(node)));
            if !in_loop {
                continue;
            }
            last = Some(i);
            // Another round may take another branch.
            if node.ancestors().any(|a| chooses(a.kind())) {
                assignment.refer(the_loop.id());
            }
        }
        if let Some(i) = last {
            assignments[i].refer(the_loop.id());
        }
    }

    // --- the table ---

    fn variable(&self, variable: u32) -> &VariableRec {
        &self.table.variables[variable as usize]
    }

    fn is_argument(&self, variable: u32) -> bool {
        super::declares_argument(self.ast.node(self.variable(variable).declaration).kind())
    }

    fn extent(&self, scope: u32) -> Extent<'a> {
        self.table.extent(self.ast, scope)
    }

    fn here(&self) -> OpenScope {
        *self.open.last().expect("the root opens a scope")
    }

    fn find(&self, name: Name) -> Option<u32> {
        let variable = self.visible[name as usize];
        (variable != NONE && self.variable(variable).scope >= self.here().sees_from)
            .then_some(variable)
    }

    /// Every variable that code here could use.
    fn accessible(&self) -> Vec<u32> {
        let sees_from = self.here().sees_from;
        let scopes = self.open.iter().filter(|scope| scope.index >= sees_from);
        scopes
            .flat_map(|scope| &self.table.scopes[scope.index as usize].variables)
            .copied()
            .collect()
    }

    fn declare_unless_visible(&mut self, name: Name, node: Node<'a>) {
        if self.find(name).is_none() {
            self.declare(name, node, None);
        }
    }

    fn declare(&mut self, name: Name, node: Node<'a>, captured_name: Option<&str>) {
        let scope = self.here().index;
        let outer = self.find(name);
        let mut variable = VariableRec {
            name,
            captured_name: captured_name.map(Into::into),
            scope,
            declaration: node.id(),
            hidden: self.visible[name as usize],
            shadows: outer,
            is_captured_by_block: false,
            assignments: Vec::new(),
            references: Vec::new(),
        };
        // `|_, _|` declares `_` anew, in the same place.
        if let Some(known) = outer
            && self.variable(known).scope == scope
        {
            let known = &mut self.table.variables[known as usize];
            variable.hidden = known.hidden;
            variable.shadows = known.shadows;
            *known = variable;
            return;
        }
        let index = self.table.variables.len() as u32;
        self.visible[name as usize] = index;
        self.table.variables.push(variable);
        self.table.scopes[scope as usize].variables.push(index);
    }

    fn assign(&mut self, name: Name, node: Node<'a>) {
        // Nothing between its declaration and this could have hidden it.
        let variable = self.find(name).expect("a variable is declared first");
        self.mark_captured(variable);
        let branch = Branch::of(node, self.extent(self.variable(variable).scope));
        let branch = branch.map(|branch| branch.child.id());
        let variable = &mut self.table.variables[variable as usize];
        if let Some(last) = variable.assignments.last_mut()
            && !variable.is_captured_by_block
            && last.branch == branch
            && !last.is_referenced()
        {
            last.is_reassigned = true;
        }
        variable.assignments.push(AssignmentRec {
            node: node.id(),
            branch,
            is_reassigned: false,
            references: Vec::new(),
            is_repeated: false,
        });
    }

    fn refer_by_name(&mut self, name: Name, node: Node<'a>) {
        // A `_1`, an `it`, or what the parser knows to be a variable and we
        // haven't seen assigned, as in `a = 1 unless a`.
        if let Some(variable) = self.find(name) {
            self.mark_captured(variable);
            self.refer(variable, node);
        }
    }

    /// Compares nodes, not scopes: in a file that is one block, what the block's
    /// call assigns is not captured by it.
    fn mark_captured(&mut self, variable: u32) {
        let here = self.table.scopes[self.here().index as usize].node;
        let home = self.table.scopes[self.variable(variable).scope as usize].node;
        if here != home && self.ast.node(here).kind().is_any_block() {
            self.table.variables[variable as usize].is_captured_by_block = true;
        }
    }

    /// Marks the assignments whose value the node may read, latest first.
    fn refer(&mut self, variable: u32, node: Node<'a>) {
        let ast = self.ast;
        let scope = self.extent(self.variable(variable).scope);
        let variable = &mut self.table.variables[variable as usize];
        variable.references.push(node.id());
        // Most variables are assigned once, outside any branch.
        let here = match &variable.assignments[..] {
            [] => return,
            all if all.iter().all(|a| a.branch.is_none()) => None,
            _ => Branch::of(node, scope),
        };
        let mut consumed: FxHashSet<NodeId> = FxHashSet::default();
        for (i, assignment) in variable.assignments.iter_mut().enumerate().rev() {
            if assignment.branch.is_some_and(|id| consumed.contains(&id)) {
                continue;
            }
            let branch = assignment.branch(ast, scope);
            let exclusive = match (branch, here) {
                (Some(branch), Some(here)) => branch.excludes(here),
                _ => false,
            };
            if !exclusive {
                assignment.refer(node.id());
            }
            // The rest matters to earlier assignments only.
            if i == 0 {
                break;
            }
            if is_in_modifier_body(ast.node(assignment.node), node) {
                continue;
            }
            let Some(branch) = branch else { break };
            if here.is_some_and(|here| here.is(branch)) {
                break;
            }
            if !branch.may_run_incompletely() && !branch.may_skip_to(node) {
                consumed.insert(branch.child.id());
            }
        }
    }
}

/// The kinds that make RuboCop take an assignment in a loop as used in the next
/// round. An `and`, say, is not one.
fn chooses(kind: Kind) -> bool {
    use Kind::*;
    matches!(kind, If | Case | CaseMatch | Rescue)
}

/// In `p(a) if (a = 1)`, the condition runs first, but it doesn't make `a` a
/// variable to its left. So an earlier assignment is needed too.
fn is_in_modifier_body(assignment: Node<'_>, reference: Node<'_>) -> bool {
    let conditional = assignment.ancestors().find_map(|node| {
        let plain = matches!(node.kind(), Kind::If | Kind::While | Kind::Until);
        let condition = node.condition().filter(|_| plain)?;
        (covers(condition, assignment) && node.is_modifier_form()).then_some((node, condition))
    });
    conditional
        .is_some_and(|(node, condition)| covers(node, reference) && !covers(condition, reference))
}
