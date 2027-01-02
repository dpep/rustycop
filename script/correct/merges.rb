#!/usr/bin/env ruby
# frozen_string_literal: true

# Records what RuboCop's corrector makes of random edits: one JSON object per line, for
# tests/correct/merges.jsonl, which src/cop/fixer.rs is compared with.
#
# usage: script/correct/merges.rb [COUNT] [SEED] > tests/correct/merges.jsonl
#
# A case has several fixes, each a list of edits [from, to, before, replacement, after], where null
# stands for no replacement. `sound` says which fixes don't undo themselves, and `merged` which then
# went into one corrector, as in RuboCop's Team: a fix that conflicts is left out.
require "json"
require "rubocop"

SOURCE = "abcdefgh"
COUNT = Integer(ARGV.fetch(0, 800))
RANDOM = Random.new(Integer(ARGV.fetch(1, 1)))
BUFFER = Parser::Source::Buffer.new("x.rb", source: SOURCE)

def text
  %w[1 2 3 45].sample(random: RANDOM)
end

def edit
  from, to = [RANDOM.rand(0..SOURCE.size), RANDOM.rand(0..SOURCE.size)].sort
  to = [to, from + RANDOM.rand(0..3)].min if RANDOM.rand < 0.5
  case RANDOM.rand(6)
  when 0, 1 then [from, to, "", "", ""]
  when 2 then [from, to, "", text, ""]
  when 3 then [from, to, text, nil, ""]
  when 4 then [from, to, "", nil, text]
  else [from, to, text, nil, text]
  end
end

def fix(edits)
  corrector = RuboCop::Cop::Corrector.new(BUFFER)
  edits.each do |from, to, before, replacement, after|
    range = Parser::Source::Range.new(BUFFER, from, to)
    replacement ? corrector.replace(range, replacement) : corrector.wrap(range, before, after)
  end
  corrector
rescue Parser::ClobberingError
  nil
end

COUNT.times do
  fixes = Array.new(RANDOM.rand(1..4)) { Array.new(RANDOM.rand(1..4)) { edit } }
  all = RuboCop::Cop::Corrector.new(BUFFER)
  correctors = fixes.map { |edits| fix(edits) }
  merged = correctors.map do |corrector|
    corrector ? !all.merge!(corrector).nil? : false
  rescue Parser::ClobberingError
    false
  end
  edits = all.as_replacements.map { |range, text| [range.begin_pos, range.end_pos, text] }
  puts JSON.generate(source: SOURCE, fixes:, sound: correctors.map { |corrector| !corrector.nil? }, merged:,
                     edits:, result: all.rewrite)
end
