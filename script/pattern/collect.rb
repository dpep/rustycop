# frozen_string_literal: true

# Prints as JSON each pattern that RuboCop and the named gems give to
# `def_node_matcher` or `def_node_search`, and those of `odd.txt`, with the
# values of the constants they use.
#
#   bundle exec ruby script/pattern/collect.rb GEM... > patterns.json

require 'json'

$patterns = []

module Collect
  %i[def_node_matcher def_node_search].each do |definer|
    define_method(definer) do |name, text, **defaults|
      file = caller_locations(1, 1).first.path[%r{/gems/([^/]+-\d[^/]*/.*)}, 1]
      $patterns << { owner: self, text: text, name: name, file: file }
      super(name, text, **defaults)
    end
  end
end

# In time for rubocop-ast's own nodes.
trace = TracePoint.new(:end) do |point|
  next unless point.self.to_s == 'RuboCop::AST::NodePattern::Macros'

  point.self.prepend(Collect)
  trace.disable
end
trace.enable

require 'rubocop'
require_relative 'shared'
require 'rubocop/cop/internal_affairs'
ARGV.each { |gem| require gem }

# Cops are loaded when they are named.
def load_all(mod, seen = {}.compare_by_identity)
  return if seen[mod]

  seen[mod] = true
  mod.constants(false).each do |name|
    const = begin
      mod.const_get(name)
    rescue StandardError, LoadError
      next
    end
    next unless Module === const

    full_name = Module.instance_method(:name).bind_call(const).to_s
    load_all(const, seen) if full_name.start_with?('RuboCop')
  end
end
load_all(RuboCop)

def constants(node, found = [])
  found << node.child if node.type == :const
  node.children.grep(RuboCop::AST::NodePattern::Node).each { |child| constants(child, found) }
  found
end

def value(owner, name)
  const = owner.class_eval(name)
  case const
  when Set then { any: const.map { |v| Shared.canon(v, {}) } }
  when Array then { any: [] } # `Array#===` is `==`, and no child is an array.
  when Regexp then { regexp: const.inspect }
  when Symbol, String, Integer then { any: [Shared.canon(const, {})] }
  else { stub: true }
  end
end

odd = File.readlines(File.join(__dir__, 'odd.txt'), chomp: true).drop(1)
odd = odd.map { |text| { owner: Object, text: text, name: 'odd', file: 'odd.txt' } }

patterns = ($patterns + odd).group_by { |pattern| pattern[:text] }.values.map do |same|
  pattern = same.first
  begin
    ast = RuboCop::AST::NodePattern::Parser.new.parse(pattern[:text])
    consts = constants(ast).uniq.to_h { |name| [name, value(pattern[:owner], name)] }
  rescue RuboCop::AST::NodePattern::Invalid
    consts = {}
  end
  { text: pattern[:text], file: pattern[:file], name: pattern[:name], uses: same.size,
    consts: consts }
end
puts JSON.pretty_generate(patterns)
