# frozen_string_literal: true

# Records what RuboCop's nodes answer, for the interpreter of Ruby cops to be
# compared with (`src/rubycop/tests.rs`).
#
#   bundle exec ruby script/rubycop/probe.rb tests/tree/*.rb > tests/rubycop/probe.txt
#
# A line per method: its name, then a hash of the answers of all nodes of a kind, in
# the order of the tree. With DETAIL=method, a line per node instead.

require "rubocop"

SKIPPED = /_type\?\z|!\z|\A(?:s|updated|append|concat|to_sexp.*|parsed_tree|to_regexp|deconstruct|class_name\?|type\?|to_ast)\z|\W\z(?<!\?)/

def text(value)
  case value
  when RuboCop::AST::Node then "#{value.type}#{text(value.loc&.expression)}"
  when Parser::Source::Range then "[#{value.begin_pos}-#{value.end_pos}]"
  when Parser::Source::Map then "loc"
  when Symbol then ":#{value}"
  when String then "\"#{value}\""
  when Array then "[#{value.map { |item| text(item) }.join(",")}]"
  when Enumerator then "each#{text(value.to_a)}"
  when Integer, Float, nil, true, false then value.inspect
  else "?"
  end
end

def answer(node, method)
  value = node
  method.to_s.split(".").each { |name| value = value.public_send(name) }
  # Which true or false object it is doesn't matter to a cop.
  method.end_with?("?") ? (value ? "yes" : "no") : text(value)
rescue StandardError
  "raises"
end

def digest(texts)
  bytes = texts.join("\n").bytes
  sum = bytes.reduce(0xcbf29ce484222325) { |hash, byte| ((hash ^ byte) * 0x100000001b3) & 0xffffffffffffffff }
  format("%08x", sum & 0xffffffff)
end

# EnsureNode#body warns, through `Kernel#warn`.
$VERBOSE = nil
nodes = ARGV.flat_map { |path| RuboCop::AST::ProcessedSource.from_file(path, 4.0).ast&.each_node.to_a }
kinds = nodes.group_by(&:type).sort
everyone = Object.instance_methods
arrays = Array.instance_methods - everyone - [:to_a]
methods = kinds.flat_map { |_, list| list.first.public_methods - everyone }.uniq - arrays
methods += %i[first_argument last_argument begin end values]
# The types that some classes answer for as well.
methods = (methods.uniq.grep_v(SKIPPED) + %i[kwsplat_type? send_type?]).sort
parts = %w[keyword begin end else selector dot operator name heredoc_body heredoc_end question colon
           double_colon in assoc assignment expression line first_line last_line column last_column]
methods += parts.map { |part| "loc.#{part}" }
methods += %w[source begin_pos end_pos column last_column line source_line].map { |name| "source_range.#{name}" }

if (method = ENV["DETAIL"])
  kinds.each { |kind, list| list.each { |node| puts "#{method} #{kind} #{text(node)} #{answer(node, method)}" } }
  exit
end
methods.each do |method|
  answers = kinds.filter_map do |kind, list|
    texts = list.map { |node| answer(node, method) }
    "#{kind}:#{digest(texts)}" unless texts.all?("raises")
  end
  puts "#{method} #{answers.join(" ")}" if answers.any?
end
