# frozen_string_literal: true

module Rustycop
  # Notes what each cop says about settings that would have allowed its offenses. RuboCop adds that up
  # over all files of a run, for `--auto-gen-config`. Here it is taken file by file instead, in the
  # words of src/cop/allowed.rs, which does the sum in the order of the files.
  module Allowed
    # These pass a String where a Symbol is due, and RuboCop then notes a style without a name.
    UNNAMED = %w[Layout/SpaceInsideHashLiteralBraces Style/MethodDefParentheses].freeze

    # In place of the directory where a cop's limits are collected.
    Limits = Struct.new(:cop, :option) do
      def mkpath; end

      def join(option)
        self.class.new(cop, option)
      end

      def write(value, **)
        Allowed.note(cop, 'limit', option, value.to_i)
      end
    end

    # In place of the settings of Layout/SpaceBeforeBlockBraces.
    Braces = Struct.new(:cop) do
      def key?(_)
        false
      end

      def []=(_, used)
        Allowed.note(cop, 'empty_braces', used, false)
      end
    end

    module_function

    def start
      @notes = {}
      state.each(&:clear)
    end

    # The notes since `start`, by cop. Each fragment of Ruby in a file gets a cop of its own, which
    # matters to those that compare arrays.
    def take(fragments = 1)
      @notes.each { |cop, notes| note(cop, 'unknown') if notes.any? { |kind,| kind == 'array' } } if fragments > 1
      # A cop that went around the methods below.
      state.flat_map(&:keys).each { |cop| note(cop, 'unknown') }
      @notes
    end

    def note(cop, *fields)
      fields.map!(&:to_s)
      notes = ((@notes ||= {})[cop] ||= [])
      notes << fields unless notes.last == fields
    end

    def state
      formatter = RuboCop::Formatter::DisabledConfigFormatter
      [formatter.config_to_allow_offenses, formatter.detected_styles]
    end

    # Takes the place of RuboCop's own methods, for good.
    def install
      RuboCop::ExcludeLimit.define_singleton_method(:cop_dir_for) { |cop| Limits.new(cop) }

      RuboCop::Cop::Base.class_eval do
        define_method(:config_to_allow_offenses) do
          Allowed.note(cop_name, 'unknown')
          {}
        end
        define_method(:config_to_allow_offenses=) do |settings|
          Allowed.note(cop_name, settings == { 'Enabled' => false } ? 'none' : 'unknown')
        end
      end

      RuboCop::Cop::ConfigurableEnforcedStyle.class_eval do
        define_method(:style_detected) do |detected|
          styles = Array(detected)
          if styles.all?(Symbol) || UNNAMED.include?(cop_name)
            styles = styles.map { |style| style if style.is_a?(Symbol) }
            Allowed.note(cop_name, 'style', style_parameter_name, *styles)
          else
            Allowed.note(cop_name, 'unknown')
          end
        end
      end

      RuboCop::Cop::ArrayMinSize.class_eval do
        define_method(:array_style_detected) { |style, size| Allowed.note(cop_name, 'array', style, size) }
        private :array_style_detected
      end

      RuboCop::Cop::Layout::SpaceBeforeBlockBraces.class_eval do
        define_method(:config_to_allow_offenses) { Braces.new(cop_name) }
        define_method(:handle_different_styles_for_empty_braces) do |used|
          Allowed.note(cop_name, 'empty_braces', used, true)
        end
        private :handle_different_styles_for_empty_braces
      end
    end
  end
end
