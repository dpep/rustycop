# frozen_string_literal: true

require_relative "comparison"
require_relative "mutator"

# Makes a sample smaller for as long as one of the differences it was chosen for stays.
class Shrinker
  ROUND = 400

  def initialize(comparison, cop)
    @comparison = comparison
    @cop = cop
  end

  # The differences of an answer, without what varies with the names and numbers in the code.
  def self.kinds(answer)
    sides = { "missing" => answer.missing, "extra" => answer.extra }
    kinds = sides.flat_map { |side, offenses| offenses.map { |offense| "#{side} #{kind(offense)}" } }
    kinds.empty? ? ["order"] : kinds.uniq.sort
  end

  def self.kind(offense)
    text = offense.is_a?(Hash) ? offense["message"] : offense.lines(chomp: true).first
    text.gsub(/`[^`]*`|'[^']*'|"[^"]*"/, "_").gsub(/\d+/, "0")
  end

  # `nil` if the sample doesn't differ when it is alone.
  def call(sample)
    @answer = @comparison.call(@cop, [sample]).first
    return unless @answer&.differs?

    @kinds = Shrinker.kinds(@answer)
    nil while smaller?(simpler_options)
    nil while smaller?(simpler_sources)
    @answer
  end

  private

  def smaller?(samples)
    samples.group_by(&:options).each_value do |same|
      answers = @comparison.call(@cop, same, until_death: @answer.died?)
      found = answers.compact.find { |answer| answer.differs? && Shrinker.kinds(answer).intersect?(@kinds) }
      return @answer = found if found
    end
    false
  end

  def simpler_options
    sample = @answer.sample
    simpler = []
    simpler << sample.dup.tap { |copy| copy.ruby = "3.4" } unless sample.ruby == "3.4"
    simpler << sample.dup.tap { |copy| copy.file = nil } if sample.file
    sample.config.each do |name, options|
      simpler << sample.dup.tap { |copy| copy.config = sample.config.except(name) }
      next if options.size < 2

      options.each_key { |key| simpler << sample.dup.tap { |copy| copy.config = sample.config.merge(name => options.except(key)) } }
    end
    simpler
  end

  def simpler_sources
    source = @answer.sample.source
    sources = [*without_lines(source), *without_nodes(source), *plainer(source)].uniq
    sources.select! { |text| text.bytesize < source.bytesize && text.valid_encoding? && !text.strip.empty? }
    sources = sources.sort_by(&:bytesize).lazy.select { |text| Mutator.valid?(text) }.first(ROUND)
    sources.map { |text| @answer.sample.dup.tap { |copy| copy.source = text } }
  end

  def without_lines(source)
    lines = source.lines
    sizes = [lines.size / 2, lines.size / 4, 3, 2, 1].uniq.select(&:positive?)
    sizes.flat_map { |size| (0..lines.size - size).map { |at| [*lines[0...at], *lines[(at + size)..]].join } }
  end

  def without_nodes(source)
    Mutator.nodes(source).flat_map do |node|
      at = node.location
      children = node.compact_child_nodes
      # With the comma or operator between them.
      pairs = children.map(&:location).each_cons(2)
      gaps = pairs.flat_map { |one, other| [[one.start_offset, other.start_offset], [one.end_offset, other.end_offset]] }
      gaps.select { |from, to| from < to }.map { |from, to| Mutator.splice(source, from, to, "") } +
        ["", "a", *children.map { |child| Mutator.text(child) }].map { |text| Mutator.splice(source, at.start_offset, at.end_offset, text) }
    end
  end

  def plainer(source)
    spaces = source.enum_for(:scan, /[ \t]+/).map { Regexp.last_match.byteoffset(0) }
    [
      source.delete("\r"), source.delete("\uFEFF"), source.gsub(/[^\x00-\x7F]+/, "e"), source.gsub(/^[ \t]+/, ""), source.gsub(/^ /, ""),
      *spaces.flat_map { |from, to| ["", " "].map { |text| Mutator.splice(source, from, to, text) } }
    ]
  end
end
