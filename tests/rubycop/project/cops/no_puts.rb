# frozen_string_literal: true

module RuboCop
  module Cop
    module Acme
      # Use the logger.
      class NoPuts < Base
        MSG = 'No `%<name>s` here (%<count>d).'

        RESTRICT_ON_SEND = %i[puts p].freeze

        def on_send(node)
          return if node.receiver

          @count = (@count || 0) + 1
          add_offense(node.loc.selector, message: format(MSG, name: node.method_name, count: @count))
        end
      end
    end
  end
end
