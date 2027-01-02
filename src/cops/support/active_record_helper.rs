//! rubocop-rails' `ActiveRecordHelper`.
//!
//! Adapted from its `mixin/active_record_helper.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::plugin::{Kind, Node};

/// `inherit_active_record_base?`: a class around the node is a model.
pub fn inherits_active_record_base(node: Node<'_>) -> bool {
    let classes = node.ancestors().filter(|it| it.kind() == Kind::Class);
    classes.filter_map(Node::parent_class).any(is_active_record)
}

/// `active_record?`
fn is_active_record(class: Node<'_>) -> bool {
    let is_module = |scope: Node<'_>| scope.is_global_const("ActiveRecord");
    class.is_global_const("ApplicationRecord")
        || class.kind() == Kind::Const
            && class.name() == Some("Base")
            && class.namespace().is_some_and(is_module)
}
