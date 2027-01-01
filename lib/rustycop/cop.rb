# frozen_string_literal: true

require "digest"
require "json"
require "open3"

module Rustycop
  # Lets RuboCop run a cop that is written in Rust: `class RuboCop::Cop::Acme::NoSleep < Rustycop::Cop; end`.
  # It asks a rustycop program that has the cop. RuboCop still decides on everything else: which files the cop
  # sees, what directives disable, what is corrected. rustycop itself goes by the Rust cop alone.
  class Cop < RuboCop::Cop::Base
    extend RuboCop::Cop::AutoCorrector

    exclude_from_registry

    Error = Class.new(RuboCop::Error)

    class << self
      # The project's own program, which has the cops: the gem's `rustycop` has only the built-in ones.
      # There is one for all classes, as rustycop itself runs all cops in one program.
      def program
        from_env = ENV.fetch("RUSTYCOP_PROGRAM", "")
        from_env.empty? ? Cop.instance_variable_get(:@program) : from_env
      end

      def program=(path)
        Cop.instance_variable_set(:@program, path)
      end
    end

    def initialize(config = nil, options = nil)
      super
      # Here an error stops RuboCop and is shown. From a callback, only `--debug` would say what is wrong.
      Program.current.check(cop_name)
    end

    def external_dependency_checksum
      Program.current.digest
    end

    def on_new_investigation
      file = Program.current.inspect(processed_source, @options)
      error = file.fetch("errors", []).find { |text| concerns_me?(text) }
      raise Error, error if error

      file["offenses"].each { |offense| report(offense) if offense["cop_name"] == cop_name }
    end

    private

    def concerns_me?(error)
      !error.start_with?("An error occurred while ") || error.include?(" #{cop_name} cop ")
    end

    def report(offense)
      at = offense["location"]
      start = processed_source.buffer.line_range(at["start_line"]).begin_pos + at["start_column"] - 1
      edits = offense.dig("correction", "edits")
      correct = edits && lambda do |corrector|
        edits.each { |edit| corrector.replace(range(edit["begin_pos"], edit["end_pos"]), edit["replacement"]) }
      end
      add_offense(range(start, start + at["length"]),
                  message: offense["message"], severity: offense["severity"].to_sym, &correct)
    end

    def range(first, last)
      Parser::Source::Range.new(processed_source.buffer, first, last)
    end

    # The program as it is on disk. All cops share one answer per source.
    class Program
      # A RuboCop server outlives builds of the program.
      def self.current
        path = Cop.program or raise Error, "Cops in Rust need the program that has them. Name it with " \
                                           "`Rustycop::Cop.program = path` or in RUSTYCOP_PROGRAM."
        path = File.expand_path(path)
        raise Error, "Cops in Rust need their program, and #{path} isn't there. Build it." unless File.file?(path)

        stamp = [path, File.mtime(path), File.size(path)]
        @current = new(path, stamp) unless @current&.stamp == stamp
        @current
      end

      attr_reader :stamp

      def initialize(path, stamp)
        @path = path
        @stamp = stamp
        @checked = []
      end

      def digest
        @digest ||= Digest::SHA256.file(@path).hexdigest
      end

      def check(cop)
        return if @checked.include?(cop)

        names = cops | [cop]
        ask(names, "check.rb", "", ["--force-default-config"])
        @checked = names
      end

      def inspect(source, options)
        return @answer if source.equal?(@source)

        @answer = ask(cops, source.file_path, source.raw_source, config(options))
        @source = source
        @answer
      end

      private

      def cops
        RuboCop::Cop::Registry.global.cops.select { |cop| cop < Cop }.map(&:cop_name)
      end

      def config(options)
        return ["--force-default-config"] if options[:force_default_config]

        options[:config] ? ["--config", options[:config]] : []
      end

      def ask(cops, path, text, config)
        command = [@path, "--for-rubocop", "--only", cops.join(","), *config, "--stdin", path]
        out, err, = Open3.capture3(*command, stdin_data: text, binmode: true)
        JSON.parse(out)["files"].first
      rescue JSON::ParserError, SystemCallError => e
        why = err.to_s.strip.empty? ? e.message : err.strip
        raise Error, "#{@path} could not run #{cops.join(", ")}:\n#{why}\nIs it built with these cops?"
      end
    end
    private_constant :Program
  end
end
