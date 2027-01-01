# frozen_string_literal: true

require_relative "../../lib/rustycop/cop"

Rustycop::Cop.program = File.expand_path("../../target/debug/examples/own_cops", __dir__)

module RuboCop
  module Cop
    module Acme
      class NoSleep < Rustycop::Cop; end
      class TodoNeedsTicket < Rustycop::Cop; end
    end
  end
end
