# frozen_string_literal: true

# usage: corpus.rb DEFAULTS.json [--mutate] < PATHS > ANSWERS.jsonl
#
# What the RuboCop on the load path says of real files, with every cop on, under the defaults of the
# version that is in question. Half the files are read as Ruby 3.4 and the others
# as 2.7, because RuboCop has another parser for each. With --mutate, of changed files instead.

require_relative "mutate"
require_relative "replay"

defaults = JSON.parse(File.read(ARGV.fetch(0)))
# What these say depends on more than the file.
SKIPPED = %w[Lint/RedundantCopDisableDirective Lint/Syntax].freeze
registry = RuboCop::Cop::Registry.global
classes = defaults.keys.grep(%r{/}).-(SKIPPED).filter_map { |cop| registry.find_by_cop_name(cop) }
sections = defaults.transform_values { |options| Recording.decode(options) }

configs = [3.4, 2.7].map do |ruby|
  Replay.project(sections.merge("AllCops" => { "TargetRubyVersion" => ruby }))
end
$stderr = StringIO.new
at_exit { $stderr = STDERR } # To say why, if this fails
$stdin.each_line(chomp: true).with_index do |path, i|
  config = configs[i % 2]
  text = File.binread(path).force_encoding(Encoding::UTF_8)
  next unless text.valid_encoding?

  texts = ARGV[1] == "--mutate" ? Mutate.variants(text, path) : { path => text }
  texts.each do |id, text|
    source = RuboCop::ProcessedSource.new(text, config.target_ruby_version,
                                          "#{Replay::ROOT}/#{path.delete_prefix('/')}", parser_engine: :default)
    source.config = config
    source.registry = registry
    unless source.valid_syntax?
      puts JSON.generate({ "cop" => "Lint/Syntax", "id" => id, "spec" => id, "answer" => "doesn't parse" })
      next
    end

    team = RuboCop::Cop::Team.new(classes.map { |cop| cop.new(config, {}) }, config, {})
    team.investigate(source).offenses.group_by(&:cop_name).each do |cop, list|
      puts JSON.generate({ "cop" => cop, "id" => id, "spec" => id, "answer" => Recording.offenses(list) })
    end
  end
end
