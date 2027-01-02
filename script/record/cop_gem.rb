# frozen_string_literal: true

require "rubocop"

# The cops that are recorded: RuboCop's own, or those of the gem that RECORD_GEM names, as
# `rubocop-rspec`. The gem comes from the bundle.
module CopGem
  NAME = ENV.fetch("RECORD_GEM", nil)

  class << self
    attr_reader :cops, :department

    def load
      core = names
      if NAME
        require NAME
        RuboCop::Plugin.integrate_plugins(RuboCop::Config.new, [NAME])
      end
      @cops = (NAME ? names - core : core).sort
      @department = @cops.first[%r{\A.+(?=/)}] if NAME
    end

    # Sections that each example of the gem has, as its specs give them to a cop.
    def shared
      @shared ||= case NAME
                  when nil, "rubocop-performance", "rubocop-rails" then {}
                  when "rubocop-rspec" then { "RSpec" => defaults.fetch("RSpec").slice("Include", "Language") }
                  else raise "what do the specs of #{NAME} have in common?"
                  end
    end

    private

    def defaults = RuboCop::ConfigLoader.default_configuration

    def names = defaults.keys.grep(%r{/})
  end
end

CopGem.load
