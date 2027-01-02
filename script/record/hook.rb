# frozen_string_literal: true

# Loaded into RuboCop's own suite (`rspec -r`). Writes one JSON line per
# investigation a spec runs: what went in, and what RuboCop answered.

require "timeout"
require "tmpdir"
require_relative "shared"

# Some specs allow a cop a second or so, which recording on a busy machine can exceed.
def Timeout.timeout(*) = yield

module Recorder
  OUT = File.open(ENV.fetch("RECORD_TO"), "w")
  PROJECTS = %r{(?:#{Regexp.escape(Dir.pwd)}|#{Regexp.escape(File.realpath(Dir.tmpdir))}/[^/]+/work)(?=/|\z)}
  FORCED = %i[autocorrect].freeze

  class << self
    attr_accessor :example, :busy, :correcting

    def record(cops, source)
      cop = cops.first
      # A team may hold a fake cop, or be under test itself.
      return yield if busy || example.nil? || cops.size != 1 || !cop.class.name.to_s.start_with?("RuboCop::Cop::")

      input = begin
        input_for(cop, source)
      rescue TypeError => e
        # Reported by build.rb, so that a dropped example is never silent.
        write("skipped" => e.message, "cop" => cop.cop_name, **where)
        nil
      end
      self.busy = true
      begin
        report = yield
      ensure
        self.busy = false
      end
      write(input.merge("observed" => Recording.offenses(report.offenses))) if input
      report
    end

    def write(entry)
      OUT.puts(JSON.generate(entry))
    end

    # The source whose corrections `expect_correction` is about to follow.
    def corrected(source, result)
      write("corrected" => Recording.encode_source(source), "to" => Recording.encode_source(result), **where)
    end

    def where
      { "spec" => example.metadata[:rerun_file_path].delete_prefix("./spec/rubocop/cop/"),
        "line" => line, "id" => example.id }
    end

    private

    # The line in the spec file itself: for a shared example, where it is included.
    def line
      file = example.metadata[:rerun_file_path]
      group = example.metadata
      while group
        return group[:line_number] if group[:file_path] == file

        group = group[:parent_example_group] || group[:example_group]
      end
      0
    end

    def input_for(cop, source)
      config = cop.config
      options = cop.instance_variable_get(:@options).to_h.except(*FORCED)
      input = where.merge(
        "cop" => cop.cop_name, "ruby" => source.ruby_version, "engine" => source.parser_engine.to_s,
        "file" => file_name(source.file_path, config), "source" => Recording.encode_source(source.raw_source),
        "config" => relocate(Recording.encode(config.to_h))
      )
      input["pass"] = true if correcting
      input["options"] = Recording.encode(options) unless options.empty?
      if cop.respond_to?(:offenses_to_check)
        # The specs before 1.89 fake a location that has no last line.
        last = ->(o) { o.location.respond_to?(:last_line) ? o.location.last_line : o.line }
        input["prior"] = cop.offenses_to_check&.map { |o| [o.cop_name, o.line, last.(o)] }
      end
      input
    end

    # Defaults and some specs hold absolute patterns under the directory the
    # config was loaded in: the suite's, or an isolated example's `work`, which
    # may even be an earlier example's. The replay's project is /project.
    def relocate(value)
      case value
      when Hash then value.transform_values { |item| relocate(item) }
      when Array then value.map { |item| relocate(item) }
      when String then value.gsub(PROJECTS, "/project")
      else value
      end
    end

    def file_name(path, config)
      return if path.nil? || path == RuboCop::ProcessedSource::STRING_SOURCE_NAME

      path = path.to_s
      # Under the suite, the project is wherever the config was loaded.
      base = "#{File.dirname(config.loaded_path.to_s)}/"
      return path.delete_prefix(base) if path.start_with?(base)

      # A temporary file's directory and name change on every run.
      path.start_with?(Dir.tmpdir, File.realpath(Dir.tmpdir)) ? "tmp/file#{File.extname(path)}" : path
    end
  end

  module Investigating
    def investigate(processed_source, **)
      Recorder.record(@cops, processed_source) { super }
    end
  end

  # `expect_correction` leaves the corrected source behind only in its
  # argument, so note the pair once it has passed.
  module Correcting
    def expect_correction(correction, loop: true, source: nil)
      before = source ? parse_annotations(source, raise_error: false).plain_source : @processed_source&.raw_source
      Recorder.correcting = true
      super.tap { Recorder.corrected(before, correction) if loop }
    ensure
      Recorder.correcting = false
    end
  end
end

# Specs of gems name files in their project by it, and the bundle that records them is elsewhere.
def Bundler.root = Pathname(ENV.fetch("RUBOCOP_SRC"))

RuboCop::Cop::Team.prepend(Recorder::Investigating)
RuboCop::Cop::Commissioner.prepend(Recorder::Investigating)
RuboCop::RSpec::ExpectOffense.prepend(Recorder::Correcting)

RSpec.configure do |config|
  config.prepend_before { |example| Recorder.example = example }
  config.append_after { Recorder.example = nil }
  config.after(:suite) { Recorder::OUT.close }
end
