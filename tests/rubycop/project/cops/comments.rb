# frozen_string_literal: true

module RuboCop
  module Cop
    module Acme
      # Says what its file's comments set.
      class Comments < Base
        IS_STRING = lambda(&:str_type?)

        # @!method string?(node)
        def_node_matcher :string?, '(send nil? :puts %1)'

        def on_new_investigation
          add_offense(processed_source.ast, message: lines.inspect)
          add_offense(processed_source.ast.children.last, message: file.inspect)
        end

        private

        def lines
          processed_source.lines.map { |line| values(MagicComment.parse(line)) }.uniq
        end

        def values(comment)
          [
            comment.frozen_string_literal, comment.frozen_string_literal?, comment.frozen_string_literal_specified?,
            comment.valid_literal_value?, comment.shareable_constant_value, comment.valid_shareable_constant_value?
          ]
        end

        def file
          [
            string_literals_frozen_by_default?, processed_source.disabled_line_ranges['Style/Foo'],
            cop_config['Inverse'].to_a, cop_config['Inverse'].key?(:!=),
            processed_source.comments.map { |c| [c.respond_to?(:line), c.respond_to?(:loc)] }.uniq,
            processed_source.ast.each_node(:send).map { |node| string?(node, IS_STRING) ? 1 : 0 },
            processed_source.ast.each_node(:send).map { |node| node.children.include?(s(:lvar, :é)) }.uniq
          ]
        end
      end
    end
  end
end
