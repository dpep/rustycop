# frozen_string_literal: true

# Tries every pattern on every node with rubocop-ast, and prints each match:
#
#   bundle exec ruby script/pattern/match.rb patterns.json sources.jsonl SHARD SHARDS
#
# `F <file> <nodes>` starts a file. After it, `<pattern> <node> <captures>` is a
# match, the captures as a CRC (or as text, with FULL=1), and
# `<pattern> <node> !` a node on which Ruby raised. `X <pattern> <error>` is a
# pattern that rubocop-ast rejects.

require 'rubocop'
require_relative 'shared'

class Stub
  def initialize(name) = @name = name
  def ===(other) = Shared.answer("%#{@name}", other, [], $ids)
  def method_missing(name, value, *args) = Shared.answer("#{@name}.#{name}", value, args, $ids)
  def respond_to_missing?(*) = true
end

class AnyOf
  def initialize(values) = @values = values.to_h { |v| [v, true] }
  def ===(other) = @values.key?(Shared.canon(other, $ids))
end

class Matcher
  def method_missing(name, value, *args) = Shared.answer(name, value, args, $ids)
  def respond_to_missing?(*) = true

  def self.build(pattern)
    np = RuboCop::AST::NodePattern.new(pattern['text'])
    klass = Class.new(self)
    code = np.match_code.dup
    pattern['consts'].each_with_index do |(name, value), i|
      klass.const_set("VALUE_#{i}", constant(name, value))
      code.gsub!(/(?<![\w:"])#{Regexp.escape(name)}(?![\w:.])/, "VALUE_#{i}")
    end
    code.scan(/(?<![\w:])([A-Z]\w*)\.[a-z]/).flatten.uniq.each do |name|
      klass.const_set(name, Stub.new(name)) unless %w[Array RuboCop].include?(name)
    end
    numbers = (1..np.positional_parameters).map { |n| "param#{n}" }
    names = np.named_parameters.to_a
    klass.class_eval(<<~RUBY)
      def call(param0#{(numbers + names).map { |p| ", #{p}" }.join})
        node = param0
        captures = Array.new(#{np.captures})
        (#{code}) ? captures : nil
      end
    RUBY
    stubs = [*numbers.map { |n| n.delete_prefix('param') }, *names].map { |name| Stub.new(name) }
    # Only a node of the tree can be `equal?` to one.
    by_identity = pattern['text'].include?('equal?(%1)')
    instance = klass.new
    lambda do |node|
      given = stubs
      given = [node.children.grep(RuboCop::AST::Node).first, *stubs.drop(1)] if by_identity
      instance.call(node, *given)
    end
  end

  def self.constant(name, value)
    if value['any'] then AnyOf.new(value['any'])
    elsif value['regexp'] then eval(value['regexp']) # rubocop:disable Security/Eval
    else Stub.new(name)
    end
  end
end

patterns = JSON.parse(File.read(ARGV[0]))
shard, shards = ARGV.values_at(2, 3).map(&:to_i)
rejected = [RuboCop::AST::NodePattern::Invalid, SyntaxError, SystemStackError, NoMethodError, TypeError]
matchers = patterns.each_with_index.filter_map do |pattern, i|
  [i, Matcher.build(pattern)]
rescue *rejected => e
  puts "X #{i} #{e.class} #{e.message.lines.first&.chomp}" if shard.zero?
  nil
end

File.foreach(ARGV[1]).with_index do |line, file|
  next unless file % shards == shard

  source = RuboCop::AST::ProcessedSource.new(JSON.parse(line)['source'], 3.4, 't.rb')
  ast = source.valid_syntax? ? source.ast : nil
  next puts("F #{file} -") unless ast

  nodes = ast.each_node.to_a
  $ids = {}.compare_by_identity
  nodes.each_with_index { |node, i| $ids[node] = i }
  puts "F #{file} #{nodes.size}"
  matchers.each do |i, matcher|
    nodes.each_with_index do |node, n|
      found = matcher.call(node)
      next unless found

      text = Shared.canon(found, $ids)
      puts "#{i} #{n} #{ENV['FULL'] ? text : Zlib.crc32(text.b)}"
    rescue NoMethodError, TypeError, ArgumentError, NameError
      puts "#{i} #{n} !"
    end
  end
end
