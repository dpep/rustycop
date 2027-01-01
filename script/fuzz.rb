#!/usr/bin/env ruby
# frozen_string_literal: true

# Nothing that goes wrong here may look like a difference, whose status is Ruby's own for a failure.
begin
  require "optparse"
  require_relative "fuzz/command"
  status = Command.new(ARGV).call
rescue StandardError, ScriptError => e
  expected = defined?(Broken) && e.is_a?(Broken) || e.class.name.start_with?("OptionParser::")
  warn "fuzz: #{expected ? e.message : e.full_message}"
  status = 2
end
exit status
