# frozen_string_literal: true

# Prints the variables RuboCop's VariableForce finds, in the text form
# `examples/scopes_dump.rs` prints ours, so the two can be compared with `diff`.
#
#   bundle exec ruby script/scopes/dump.rb [--digest] RUBY_VERSION FILE...
#
# `-` reads the paths from stdin. `--digest` prints one `crc32 lines path` line per
# file instead. Nodes are numbered in preorder.
#
# One difference is left out on purpose: RuboCop lists a loop once for every reason
# it has to take an assignment as read, and this lists it once.

require 'rubocop'
require 'zlib'

# Stands in for a cop that joins the force.
class Recorder
  def initialize(root)
    @ids = {}.compare_by_identity
    root.each_node { |node| @ids[node] = @ids.size }
    @shadows = {}.compare_by_identity
    @lines = []
  end

  def to_s
    @lines.map { |line| "#{line}\n" }.join
  end

  def before_declaring_variable(variable, table)
    outer = table.find_variable(variable.name)
    return unless outer

    # `|_, _|` declares `_` anew.
    outer = @shadows[outer] if outer.scope.equal?(variable.scope)
    @shadows[variable] = outer
  end

  def after_leaving_scope(scope, _table)
    body = scope.body_node
    hash = scope.each_node.reduce(0) { |sum, node| ((sum * 31) + id(node)) & 0xffffffff }
    top = ' top' if scope.naked_top_level?
    @lines << "scope #{id(scope.node)}#{top} body=#{body ? id(body) : '-'} nodes=#{hash}"
    scope.variables.each_value { |variable| variable(variable) }
  end

  private

  def id(node)
    @ids.fetch(node)
  end

  def variable(variable)
    outer = @shadows[variable]
    @lines << [
      "  #{variable.name} #{id(variable.declaration_node)}",
      outer && "shadows=#{id(outer.declaration_node)}",
      variable.argument? && 'argument',
      variable.method_argument? && 'method_argument',
      variable.block_argument? && 'block_argument',
      variable.keyword_argument? && 'keyword_argument',
      variable.explicit_block_local_variable? && 'block_local',
      variable.captured_by_block? && 'captured',
      variable.used? && 'used'
    ].select(&:itself).join(' ')
    variable.references.each { |reference| reference(reference) }
    variable.assignments.each { |assignment| assignment(assignment) }
  end

  def reference(reference)
    @lines << [
      "    ref #{id(reference.node)}",
      branches(reference.branch),
      !reference.explicit? && 'implicit'
    ].select(&:itself).join(' ')
  end

  def assignment(assignment)
    outer = assignment.meta_assignment_node
    readers = assignment.references.map { |node| id(node) }.uniq
    @lines << [
      "    asgn #{id(assignment.node)}",
      branches(assignment.branch),
      outer && "outer=#{id(outer)}",
      assignment.referenced? && 'referenced',
      assignment.reassigned? && 'reassigned',
      assignment.used? && 'used',
      assignment.regexp_named_capture? && 'regexp',
      assignment.exception_assignment? && 'exception',
      assignment.operator_assignment? && 'operator',
      assignment.multiple_assignment? && 'multiple',
      assignment.rest_assignment? && 'rest',
      assignment.for_assignment? && 'for',
      !readers.empty? && "by=#{readers.join(',')}"
    ].select(&:itself).join(' ')
  end

  def branches(branch)
    return unless branch

    all = branch.each_ancestor(include_self: true).map do |each|
      "#{id(each.child_node)}#{'!' if each.may_run_incompletely?}"
    end
    "in=#{all.join(',')}"
  end
end

def dump(source)
  return "!invalid\n" unless source.valid_syntax?
  return '' unless source.ast

  recorder = Recorder.new(source.ast)
  RuboCop::Cop::VariableForce.new([recorder]).investigate(source)
  recorder.to_s
end

digest = ARGV.delete('--digest')
version = Float(ARGV.shift)
paths = ARGV == ['-'] ? $stdin.readlines(chomp: true) : ARGV

paths.each do |path|
  out = dump(RuboCop::AST::ProcessedSource.from_file(path, version))
  puts digest ? "#{Zlib.crc32(out)} #{out.count("\n")} #{path}" : "# #{path}\n#{out}"
end
