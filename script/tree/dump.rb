# frozen_string_literal: true

# Prints RuboCop's own syntax tree in the text form `examples/tree_dump.rs`
# prints ours, so the two can be compared with `diff`.
#
#   bundle exec ruby script/tree/dump.rb [--digest] RUBY_VERSION FILE...
#
# One line per node, in preorder:
#   type begin end name:begin-end ... | children
# Offsets count characters. A child node prints as `N`, anything else as its value.
# `--digest` prints one `crc32 nodes path` line per file instead.

require 'rubocop'
require 'zlib'

def escape(text)
  text.b.gsub(/[^!-~]|\\/n) { |byte| format('\x%02x', byte.ord) }
end

def child(value)
  case value
  when nil then 'nil'
  when RuboCop::AST::Node then 'N'
  when Symbol then ":#{escape(value.to_s)}"
  when String then "\"#{escape(value)}\""
  when Integer then value.to_s
  when Float then "f#{[value].pack('G').unpack1('H*')}"
  when Rational then 'R'
  when Complex then 'C'
  else raise "unexpected child #{value.inspect}"
  end
end

def locations(map)
  names = map.instance_variables - %i[@node @expression]
  names.filter_map do |name|
    range = map.instance_variable_get(name)
    "#{name.to_s.delete('@')}:#{range.begin_pos}-#{range.end_pos}" if range
  end.sort
end

def dump(node, out)
  range = node.loc&.expression
  span = range ? "#{range.begin_pos} #{range.end_pos}" : '- -'
  parts = node.loc ? locations(node.loc) : []
  out << ([node.type, span, *parts, '|', *node.children.map { |c| child(c) }].join(' ') << "\n")
  node.children.each { |c| dump(c, out) if c.is_a?(RuboCop::AST::Node) }
end

digest = ARGV.delete('--digest')
version = Float(ARGV.shift)
paths = ARGV == ['-'] ? $stdin.readlines(chomp: true) : ARGV

paths.each do |path|
  source = RuboCop::AST::ProcessedSource.from_file(path, version)
  out = +''
  if !source.valid_syntax?
    out << "!invalid\n"
  elsif source.ast
    dump(source.ast, out)
  end
  puts digest ? "#{Zlib.crc32(out)} #{out.count("\n")} #{path}" : "# #{path}\n#{out}"
end
