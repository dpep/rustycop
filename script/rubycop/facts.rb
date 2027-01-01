# frozen_string_literal: true

# Prints what the interpreter of Ruby cops has to know of RuboCop's classes:
# which nodes have which methods, and what a cop inherits. Our node API answers
# "nothing" where RuboCop raises, and a cop must not notice the difference.
#
#   bundle exec ruby script/rubycop/facts.rb tests/tree/*.rb > src/rubycop/facts.txt
#
# One fact per line: `node NAME: KIND ...`, `loc NAME: KIND ...`, `base NAME` and so on.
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
# The instance variables of a cop that RuboCop uses.
own = RuboCop::Cop
files = [base, own::Util, own::IgnoredNode, own::AutocorrectLogic].map do |mod|
  own.const_source_location(mod.name).first
end
files.flat_map { |file| File.readlines(file).grep_v(/^\s*#/).join.scan(/@[a-z_]+\b/) }.uniq.sort.each { |name| puts "ivar #{name}" }

# What a cop's class answers, hooks such as `inherited` included.
(base.methods + base.private_methods).uniq.sort.each { |name| puts "class #{name}" }

# The node types whose class is, or inherits from, this one.
builder = RuboCop::AST::Builder
classes = kinds.keys.to_h { |kind| [kind, builder::NODE_MAP.fetch(kind, RuboCop::AST::Node)] }
all = RuboCop::AST.constants.map { |name| RuboCop::AST.const_get(name) }
all.grep(Class).select { |klass| klass < RuboCop::AST::Node }.sort_by(&:name).each do |klass|
  puts "kind #{klass}: #{classes.select { |_, own| own <= klass }.keys.sort.join(' ')}"
end

# All that is called `RuboCop::...`: cops, other classes and modules, and the
# constants of those that only hold others. A cop file that defines one of these
# changes RuboCop's own.
def walk(mod, path, seen, into)
  return if seen.include?(mod)

  seen << mod
  plain = !mod.is_a?(Class) && (mod.instance_methods(false) + mod.private_instance_methods(false)).empty? &&
          mod.singleton_methods(false).empty?
  into[path] = mod.is_a?(Class) && mod < RuboCop::Cop::Base ? 'cop' : 'module' unless plain
  mod.constants(false).each do |name|
    value = mod.const_get(name)
    if value.is_a?(Module) && Module.instance_method(:name).bind_call(value) == "#{path}::#{name}"
      walk(value, "#{path}::#{name}", seen, into)
    elsif plain || mod == RuboCop::Cop::Base
      into["#{path}::#{name}"] = 'constant'
    end
  end
end
owned = {}
walk(RuboCop, 'RuboCop', [], owned)
owned.sort.each { |name, what| puts "#{what} #{name}" }
