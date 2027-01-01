# frozen_string_literal: true

# What another version of RuboCop says of the examples in tests/fixtures/rubocop,
# in the same format. It tells which versions a cop here holds for:
#
#   bundle exec ruby script/rubycop/answer_again.rb OUT
#   FIXTURES=OUT cargo run --release --example rubocops_cops -- RUBOCOP_GEM RUBOCOP_AST_GEM
#
# The config is the example's, and that version's defaults for options that it
# doesn't have. Cops and syntax that the version doesn't know are left out.

require "digest"
require "fileutils"
require_relative "../record/replay"

module AnswerAgain
  ROOT = File.expand_path("../../tests/fixtures/rubocop", __dir__)

  # Versions before Prism came don't take an engine.
  module WithoutEngine
    def new(source, ruby, path = nil, **) = super(source, ruby, path)
  end

  # Before 1.92 the JSON had no corrections, though an offense did.
  module WithCorrections
    def hash_for_offense(offense)
      hash = super
      edits = offense.corrector&.as_replacements.to_a.map do |range, text|
        { begin_pos: range.begin_pos, end_pos: range.end_pos, replacement: text }
      end
      options = AnswerAgain.options
      return hash if edits.empty? || options["AutoCorrect"].to_s == "false" || options["AutoCorrect"] == "disabled"

      hash.merge(correction: { safe: options.fetch("Safe", true) && options.fetch("SafeAutoCorrect", true), edits: })
    end
  end

  # The cop's config in the example that is being linted.
  def self.options = @options

  module_function

  def call(out)
    RuboCop::Formatter::JSONFormatter.prepend(WithCorrections) unless RuboCop::Cop::Offense.method_defined?(:corrections)
    parameters = RuboCop::ProcessedSource.instance_method(:initialize).parameters
    RuboCop::ProcessedSource.singleton_class.prepend(WithoutEngine) unless parameters.include?(%i[key parser_engine])
    rows = Dir["**/*.json", base: ROOT].sort.filter_map { |path| cop(path, out) }
    File.write(File.join(out, "index.tsv"), rows.map { |row| "#{row.join("\t")}\n" }.join)
  end

  def cop(path, out)
    file = JSON.parse(File.read(File.join(ROOT, path)))
    name = file["cop"]
    return warn("missing\t#{name}") unless RuboCop::Cop::Registry.global.find_by_cop_name(name)

    own = RuboCop::ConfigLoader.default_configuration.for_cop(name).to_h
    file["defaults"] = Recording.encode(own).slice(*own.keys.grep(/Style|Max|Min|Allow|Ignore|Exclude|Methods/) - %w[StyleGuide])
                                .merge(file["defaults"])
    asked = file["examples"].size
    changed = 0
    file["examples"] = file["examples"].filter_map do |example|
      answered = answer(example, name, file["defaults"])
      changed += 1 if answered && answered != example
      answered
    end
    warn([name, asked, file["examples"].size, changed].join("\t"))
    return if file["examples"].empty?

    text = JSON.generate(file.merge("rubocop" => RuboCop::Version::STRING))
    FileUtils.mkdir_p(File.dirname(File.join(out, path)))
    File.write(File.join(out, path), text)
    [name, file["examples"].size, fnv1a(text)]
  end

  # nil if that version can't be asked.
  def answer(example, cop, defaults)
    input = expand(example, cop, defaults)
    example = example.except("offenses", "allows", "left", "left_allows")
    example.merge!(results(input, "offenses", "allows", always: true))
    return example unless example["corrected"]

    example.merge(results(input.merge("source" => example["corrected"]), "left", "left_allows"))
  rescue StandardError, NotImplementedError
    nil
  end

  def expand(example, cop, defaults)
    config = example.fetch("config", {}).dup
    config[cop] = defaults.merge(config.fetch(cop, {})) unless example["bare"]
    config["AllCops"] = { "TargetRubyVersion" => example["ruby"].to_f }.merge(config.fetch("AllCops", {}))
    example.slice("file", "source", "prior")
           .merge("cop" => cop, "ruby" => example["ruby"].to_f, "config" => config)
  end

  def results(input, offenses, notes, always: false)
    @options = input["config"].fetch(input["cop"], {})
    found, allowed = Replay.with_notes(input)
    { offenses => found, notes => allowed }.reject { |key, value| value.empty? && !(always && key == offenses) }
  end

  def fnv1a(text)
    hash = text.each_byte.reduce(0xcbf29ce484222325) { |sum, byte| ((sum ^ byte) * 0x100000001b3) & 0xffffffffffffffff }
    format("%016x", hash)
  end
end

Rustycop::Allowed.install
AnswerAgain.call(ARGV.fetch(0))
