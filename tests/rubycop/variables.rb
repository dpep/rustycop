module RuboCop
  module Cop
    module Test
      # Lists all it is told of a file's variables. RuboCop's answers, for the code in tests/scopes:
      #
      #   ruby script/rubycop/lint.rb tests/rubycop/variables.rb < PATHS > tests/rubycop/variables.jsonl
      class Variables < Base
        def self.joining_forces
          VariableForce
        end

        def on_new_investigation = @lines = [:start]
        def on_lvasgn(node) = @lines << [:lvasgn, place(node)]
        def on_investigation_end = add_offense(processed_source.ast, message: @lines.inspect)

        def after_leaving_scope(scope, _table)
          @lines << [:scope, place(scope.node), scope.variables.size]
          scope.variables.each_value { |variable| describe(variable) }
        end

        private

        def describe(variable)
          @lines << [variable.name, place(variable.declaration_node), place(variable.scope.node), variable.used?,
                     variable.referenced?, variable.captured_by_block?, variable.argument?]
          variable.assignments.each do |assignment|
            @lines << [:assigned, place(assignment.node), assignment.variable.name, assignment.used?,
                       assignment.referenced?, assignment.reassigned?]
          end
          @lines << variable.references.map { |reference| [place(reference.node), reference.explicit?] }
        end

        def place(node)
          [node.type, node.source_range.begin_pos]
        end
      end

      class Readers < Base
        def self.joining_forces = ::RuboCop::Cop::VariableForce

        def after_leaving_scope(scope, _)
          scope.variables.each do |name, variable|
            variable.assignments.each do |assignment|
              readers = assignment.references.map { |node| node.source_range.begin_pos }
              add_offense(assignment.node, message: "#{name} #{readers.inspect}")
            end
          end
        end
      end
    end
  end
end
