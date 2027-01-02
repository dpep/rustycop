# frozen_string_literal: true

require "rbconfig"
require_relative "../rustycop"

module Rustycop
  # Has `rubocop` start `rustycop` in its place, in a project that asks for it. See docs/keep-calling-rubocop.md.
  #
  # From `.rubocop`, RuboCop loads this while it reads its options: before config, stdin and output. From the
  # `require` in `.rubocop.yml` it has read stdin, and nothing else is lost.
  module Takeover
    # RuboCop runs these itself. rustycop would start it again for them, or means something else by them.
    STAYS = /\A(?:-[dhrvV]|--(?:lsp|mcp|editor-mode|init|debug|help|explain|profile|memory|plugin|require|
              version|verbose-version|server|no-server|start-server|stop-server|restart-server|server-status|auto-correct|safe-auto|disable-unc|diff))/x.freeze
    # And these, unless it is REFERENCE.
    CORRECTS = /\A(?:-[aAx]|--(?:autocorrect|fix-layout))/.freeze

    REFERENCE = "1.93.0"
    OLDEST = "1.88.0"

    class << self
      def start
        return unless wanted?

        why = obstacle
        return say("RuboCop runs, because #{why}.") if why

        say("running in place of RuboCop.") if $stderr.tty?
        $stdout.flush
        ENV["RUSTYCOP_TAKEN_OVER"] = description
        exec([program, program], *ARGV)
      rescue SystemCallError => e
        say("RuboCop runs, because #{program} can't: #{e.message}.")
      end

      private

      def wanted?
        # A program from before the takeover starts RuboCop without switching it off.
        return false if ENV["RUSTYCOP_TAKEN_OVER"]

        ENV["RUSTYCOP_TAKEOVER"] != "off" && command? && ARGV.grep(STAYS).empty? && !stdin_read? &&
          (RuboCop::Version::STRING == REFERENCE || ARGV.grep(CORRECTS).empty?)
      end

      # Not a server, nor a program that has RuboCop as a library: haml-lint, Ruby LSP, a Rake task.
      def command?
        File.basename($PROGRAM_NAME) == "rubocop" && !$PROGRAM_NAME.start_with?("rubocop --server")
      end

      def stdin_read?
        ARGV.grep(/\A(?:-s|--stdin)/).any? && caller_locations.any? { |at| at.path.end_with?("/config_loader.rb") }
      end

      def obstacle
        version = RuboCop::Version::STRING
        known = Gem::Version.new(version).between?(Gem::Version.new(OLDEST), Gem::Version.new(REFERENCE))
        return "rustycop doesn't know version #{version}" unless known
        # rustycop reads the defaults of other versions from the bundle.
        return "rustycop needs `bundle exec rubocop` for version #{version}" unless
          version == REFERENCE || ENV["BUNDLE_GEMFILE"]

        "#{program} is missing" unless File.file?(program)
      end

      def program
        named = ENV.fetch("RUSTYCOP_PROGRAM", "")
        named.empty? ? EXECUTABLE : File.expand_path(named)
      end

      # Read by src/fallback/command.rs.
      def description
        [RuboCop::Version::STRING, RbConfig.ruby, File.join(RuboCop::ConfigLoader::RUBOCOP_HOME, "exe/rubocop"),
         "ruby_engine=#{RUBY_ENGINE}", "ruby_version=#{RUBY_VERSION}", "ruby_patchlevel=#{RUBY_PATCHLEVEL}",
         "ruby_platform=#{RUBY_PLATFORM}"].join("\n")
      end

      def say(text)
        warn "rustycop: #{text}"
      end
    end
  end
end

Rustycop::Takeover.start
