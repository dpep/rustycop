# frozen_string_literal: true

require_relative "rustycop/version"

module Rustycop
  # Where installing the gem puts the program.
  EXECUTABLE = File.expand_path("../libexec/bin/rustycop", __dir__)
end
