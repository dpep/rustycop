# frozen_string_literal: true

# What both sides of the comparison agree on: how a value is written down, and
# how a function that a pattern calls answers.

require 'json'
require 'zlib'

module Shared
  module_function

  # A node is its place in the tree, in preorder.
  def canon(value, ids)
    case value
    when nil then 'nil'
    when RuboCop::AST::Node then "N#{ids[value]}"
    when Symbol then ":#{value}"
    when String then "\"#{value}\""
    when Integer then value.bit_length > 63 ? 'B' : "i#{value}"
    when Float then "f#{[value].pack('G').unpack1('H*')}"
    when Rational then 'R'
    when Complex then 'C'
    when Array then "[#{value.map { |v| canon(v, ids) }.join(',')}]"
    else 'P'
    end
  end

  # The cops' own functions are not what is compared, so each is replaced by
  # one that says yes to three things in four, whatever they are.
  def answer(name, value, args, ids)
    args = args.map { |arg| canon(arg, ids) }
    Zlib.crc32("#{name}(#{canon(value, ids)};#{args.join(',')})".b) % 4 != 0
  end
end
