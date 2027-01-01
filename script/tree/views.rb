# frozen_string_literal: true

# Prints what rubocop-ast's node methods answer for every node of a file, for
# the `tree` test to compare with the accessors in src/tree/views.rs.
#
#   bundle exec ruby script/tree/views.rb RUBY_VERSION FILE
#
# One line per node, in preorder: `index type name=value ...`. Nodes print as
# their index, lists as `[a,b]`, true as the bare name. Nil, false and empty
# answers are left out, and so are methods that a node's class doesn't have.

require 'rubocop'

# Our name => RuboCop's, when they differ by more than `is_` and `?`.
METHODS = {
  'receiver' => :receiver, 'method_name' => :method_name, 'selector' => :selector,
  'arguments' => ->(n) { n.arguments.to_a }, 'first_argument' => :first_argument,
  'last_argument' => :last_argument, 'has_splat_argument' => ->(n) { n.splat_argument? unless n.any_block_type? },
  'has_block_argument' => ->(n) { n.block_argument? unless n.any_block_type? },
  'is_parenthesized' => :parenthesized?,
  'body' => ->(n) { n.body unless n.ensure_type? || n.type?(:case, :case_match) },
  'condition' => :condition,
  'is_modifier_form' => :modifier_form?, 'has_then' => :then?, 'has_do' => :do?,
  'has_else' => ->(n) { n.else? && true }, 'branches' => :branches, 'else_branch' => :else_branch,
  'is_value_used' => :value_used?, 'is_guard_clause' => ->(n) { n.guard_clause? && true },
  'block_node' => :block_node, 'is_macro' => :macro?,
  'is_bare_access_modifier' => :bare_access_modifier?,
  'is_non_bare_access_modifier' => :non_bare_access_modifier?,
  'def_modifier' => ->(n) { n.def_modifier if n.send_type? },
  'is_setter_method' => ->(n) { n.setter_method? if n.call_type? },
  'is_command_call' => :command_call?,
  'is_dot' => :dot?, 'is_double_colon' => :double_colon?,
  'is_safe_navigation' => :safe_navigation?, 'is_implicit_call' => :implicit_call?,
  'is_unary_operation' => :unary_operation?, 'is_binary_operation' => :binary_operation?,
  'is_arithmetic_operation' => :arithmetic_operation?, 'is_prefix_not' => :prefix_not?,
  'is_prefix_bang' => :prefix_bang?, 'is_chained' => :chained?, 'is_argument' => :argument?,
  'is_operator_method' => :operator_method?, 'is_comparison_method' => :comparison_method?,
  'is_assignment_method' => :assignment_method?, 'is_predicate_method' => :predicate_method?,
  'is_bang_method' => :bang_method?, 'is_camel_case_method' => :camel_case_method?,
  'send_node' => :send_node,
  'has_braces' => :braces?, 'has_keywords' => :keywords?,
  'is_single_line_block' => ->(n) { n.single_line? if n.any_block_type? },
  'is_lambda' => ->(n) { n.lambda? if n.any_block_type? },
  'is_lambda_literal' => :lambda_literal?, 'is_proc' => :proc?,
  'is_class_constructor' => :class_constructor?, 'is_endless' => :endless?,
  'is_argument_forwarding' => :argument_forwarding?, 'default_value' => :default_value,
  'namespace' => :namespace, 'const_name' => :const_name, 'assignments' => :assignments,
  'is_if' => :if?, 'is_unless' => :unless?, 'is_elsif' => :elsif?, 'is_ternary' => :ternary?,
  'if_branch' => :if_branch, 'is_elsif_conditional' => :elsif_conditional?,
  'when_branches' => :when_branches, 'in_pattern_branches' => :in_pattern_branches,
  'conditions' => ->(n) { n.conditions if n.when_type? }, 'pattern' => :pattern,
  'resbody_branches' => :resbody_branches, 'exceptions' => :exceptions,
  'exception_variable' => :exception_variable, 'rescue_node' => :rescue_node,
  'ensure_node' => :ensure_node, 'ensure_branch' => ->(n) { n.branch if n.ensure_type? },
  'is_logical_operator' => :logical_operator?, 'is_semantic_operator' => :semantic_operator?,
  'is_single_quoted' => ->(n) { n.single_quoted? if n.str_type? },
  'is_double_quoted' => ->(n) { n.double_quoted? if n.str_type? },
  'is_character_literal' => ->(n) { n.character_literal? if n.str_type? },
  'is_heredoc' => :heredoc?, 'is_percent_literal' => :percent_literal?,
  'has_square_brackets' => :square_brackets?, 'is_bracketed' => :bracketed?,
  'pairs' => :pairs, 'key' => :key,
  'pair_value' => ->(n) { n.value if n.respond_to?(:key) },
  'has_hash_rocket' => :hash_rocket?, 'has_colon' => :colon?,
  'is_value_omission' => :value_omission?, 'regopt' => :regopt,
  'is_slash_literal' => :slash_literal?,
  'range_begin' => ->(n) { n.begin if n.range_type? },
  'range_end' => ->(n) { n.end if n.range_type? },
  'identifier' => :identifier, 'parent_class' => :parent_class,
  'operator' => :operator, 'rhs' => ->(n) { n.rhs if n.respond_to?(:rhs) },
  'sibling_index' => :sibling_index, 'is_literal' => :literal?,
  'is_basic_literal' => :basic_literal?, 'is_truthy_literal' => :truthy_literal?,
  'is_mutable_literal' => :mutable_literal?, 'is_assignment' => :assignment?,
  'is_conditional' => :conditional?, 'first_line' => :first_line, 'last_line' => :last_line
}.freeze

def text(value, index)
  case value
  when RuboCop::AST::Node then index.fetch(value)
  when Parser::Source::Range then "#{value.begin_pos}-#{value.end_pos}"
  when Array then "[#{value.map { |v| v ? text(v, index) : 'nil' }.join(',')}]"
  else value.to_s
  end
end

def answer(node, method)
  return method.call(node) unless method.is_a?(Symbol)

  node.public_send(method) if node.respond_to?(method)
rescue NoMethodError # of a method the class lacks, or a range the node lacks
  nil
end

version, path = ARGV
source = RuboCop::AST::ProcessedSource.from_file(path, Float(version))
nodes = source.ast.each_node.to_a
index = {}.compare_by_identity
nodes.each_with_index { |node, i| index[node] = i }
nodes.each_with_index do |node, i|
  answers = METHODS.filter_map do |name, method|
    value = answer(node, method)
    next if value.nil? || value == false || value == []

    value == true ? name : "#{name}=#{text(value, index)}"
  end
  puts [i, node.type, *answers].join(' ')
end
