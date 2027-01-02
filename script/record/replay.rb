# frozen_string_literal: true

require "rubocop"
require "rubocop/cop/internal_affairs"
require_relative "cop_gem"
require_relative "shared"
require_relative "../../src/fallback/allowed"

# Runs one recorded input through RuboCop again, away from its spec: a fresh
# cop, a plain lint run, the parser the command line would pick, and nothing but
# what the fixture holds. Its answer is the expectation. Where it differs from
# what the spec saw, the example depends on something a fixture does not carry.
class Replay
  # Files are linted as if they lived here, so that a message naming a path is
  # the same on every machine. It must not exist: no fixture depends on a disk.
  ROOT = "/project"
  abort "#{ROOT} exists" if File.exist?(ROOT)
  RuboCop::PathUtil.instance_variable_set(:@pwd, ROOT)

  def self.call(...) = new(...).offenses

  # Offenses, what the cop notes for a todo file, and the offenses that directives suppress.
  def self.with_notes(...)
    Rustycop::Allowed.start
    replay = new(...)
    offenses = replay.offenses
    [offenses, Rustycop::Allowed.take.values.flatten(1), replay.suppressed]
  end

  # Its config.
  def self.project(sections)
    RuboCop::Config.new(sections, "#{ROOT}/.rubocop.yml").tap do |config|
      # Otherwise read from a lockfile, which the project does not have.
      rails = config.for_all_cops["TargetRailsVersion"] || RuboCop::Config::DEFAULT_RAILS_VERSION
      config.define_singleton_method(:gem_versions_in_target) { { "railties" => Gem::Version.new(rails) } }
      config.define_singleton_method(:path_sourced_gems_in_target) { [] }
    end
  end

  def initialize(input, engine: :default, options: {})
    @input = input
    @engine = engine
    @options = options
  end

  def offenses
    Recording.offenses(found)
  end

  def suppressed
    Recording.offenses(found, suppressed: true)
  end

  private

  def found = @found ||= team.investigate(source).offenses

  def team = RuboCop::Cop::Team.new([cop], config, raise_error: true)

  def cop_class = @cop_class ||= RuboCop::Cop::Registry.global.find_by_cop_name(@input["cop"])

  def cop
    return cop_class.new(config, @options.dup) unless @input.key?("prior")

    cop_class.new(config, @options.dup, prior_offenses)
  end

  Location = Struct.new(:line, :last_line, :column)

  def prior_offenses
    @input["prior"]&.map do |name, line, last_line|
      RuboCop::Cop::Offense.new(:convention, Location.new(line, last_line, 0), "", name, :uncorrected)
    end
  end

  def source
    file = @input["file"]
    file = File.join(ROOT, file) if file && !file.start_with?("/", "(")
    RuboCop::ProcessedSource.new(Recording.decode_source(@input["source"]), @input["ruby"], file,
                                 parser_engine: @engine).tap do |source|
      source.config = config
      source.registry = registry
    end
  end

  def registry
    classes = config.keys.flat_map { |key| RuboCop::Cop::Registry.global.find_cops_by_directive(key) }
    RuboCop::Cop::Registry.new((classes << cop_class).compact.uniq)
  end

  def config = @config ||= self.class.project(Recording.decode(@input["config"]))
end
