# frozen_string_literal: true

module RuboCop
  module Cop
    module Acme
      # Says what its settings are.
      class Settings < Base
        QUESTIONS = %i[own others whole].freeze

        def on_new_investigation
          QUESTIONS.each do |question|
            add_offense(processed_source.ast, message: send_to(question)) if processed_source[0] == "# #{question}"
          end
        end

        private

        def send_to(question)
          case question
          when :own then own
          when :others then others
          else whole
          end
        end

        def own
          [
            cop_config['Max'], max + 1, cop_config['Names'], cop_config['Names'].include?('a'), cop_config['Owner'],
            cop_config['Enabled'], cop_config['Missing'], cop_config.key?('Missing'), cop_config.fetch('Missing', :none),
            cop_config['Words'].match?('BAR'), cop_config['Words'].match?('bark')
          ].inspect
        end

        def others
          [
            config.for_cop('Layout/LineLength')['Max'], config['Layout/LineLength'].fetch('Max'),
            config.for_cop('Style/StringLiterals')['EnforcedStyle'], config.for_cop('Acme/NoPuts')['Exclude'].size,
            config.for_cop('Style/FrozenStringLiteralComment')['Enabled'], config['Acme/Missing'],
            config.for_badge(self.class.badge)['Max'], config.cop_enabled?('Style/StringLiterals'),
            config.cop_enabled?('Style/FrozenStringLiteralComment')
          ].inspect
        end

        def whole
          [
            config.for_all_cops['TargetRubyVersion'].to_s, target_ruby_version >= 3.2, target_ruby_version == 3.3,
            config.target_rails_version > 4.0, cop_name, config.file_to_exclude?(processed_source.file_path)
          ].inspect
        end

        def max
          @max ||= cop_config.fetch('Max', 1)
        end
      end
    end
  end
end
