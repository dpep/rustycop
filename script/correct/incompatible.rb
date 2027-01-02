#!/usr/bin/env ruby
# frozen_string_literal: true

# Lists the cops that don't correct in the same round as certain others, as each says in
# `autocorrect_incompatible_with`.
#
# usage: script/correct/incompatible.rb > src/engine/incompatible.tsv
require "rubocop"

registry = RuboCop::Cop::Registry.global
registry.names.each do |name|
  others = registry.find_by_cop_name(name).autocorrect_incompatible_with.map(&:cop_name)
  puts [name, *others].join("\t") if others.any?
end
