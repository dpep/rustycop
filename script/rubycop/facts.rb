# frozen_string_literal: true

# Prints what the interpreter of Ruby cops has to know of RuboCop's classes:
# which nodes have which methods, and what a cop inherits. Our node API answers
# "nothing" where RuboCop raises, and a cop must not notice the difference.
#
#   bundle exec ruby script/rubycop/facts.rb tests/tree/*.rb > src/rubycop/facts.txt
#
# One fact per line: `node NAME: KIND ...`, `loc NAME: KIND ...`, or `base NAME`.
# A location counts for a kind when every node of that kind in FILEs has it.

require 'rubocop'

nodes = ARGV.flat_map do |path|
  RuboCop::AST::ProcessedSource.from_file(path, 4.0).ast.each_node.to_a
end
kinds = nodes.group_by(&:type)

def print_all(label, by_kind)
  names = by_kind.values.reduce(:|).sort
  names.each do |name|
    having = by_kind.select { |_, methods| methods.include?(name) }.keys
    list = having.size == by_kind.size ? '*' : having.sort.join(' ')
    puts "#{label} #{name}: #{list}"
  end
end

everyone = Object.instance_methods
print_all('node', kinds.transform_values { |list| list.map { |n| n.public_methods - everyone }.reduce(:&) })

located = kinds.transform_values { |list| list.select { |node| node.loc&.expression } }.reject { |_, list| list.empty? }
print_all('loc', located.transform_values { |list| list.map { |n| n.loc.public_methods - everyone }.reduce(:&) })

base = RuboCop::Cop::Base
(base.instance_methods + base.private_instance_methods - everyone - Object.private_instance_methods).sort.each do |name|
  puts "base #{name}"
end
