# frozen_string_literal: true

# rustycop runs the project's RuboCop with `--require` naming this file, for the cops and files it
# can't handle itself. They talk through files in this one's directory, in the format of wire.rs:
#
#   job      rustycop, before the start: options, its own cops, one file per config, how many workers
#   known    rustycop, before the start: the hello of an earlier run, if it has one that should still hold
#   hello    RuboCop, once the config is loaded: what it is, and what would change rustycop's part
#   work1    rustycop: the files to inspect; work2 and so on may follow, and an empty one is the last. `serial`
#            on top asks for one after the other, in this process
#   results  RuboCop: one block per file, and a line after each round
#
# Nothing else it writes matters: rustycop shows it to the user as it is.
#
# It relies on RuboCop's internals, which is safe because it runs only in versions that were tried:
# the reference, and those that src/versions.tsv has evidence for, where it also compares how both
# sides read the config.
require 'fileutils'
require_relative 'allowed'

module Rustycop
  DIR = __dir__
  EXPECTED = File.read(File.join(DIR, 'version'))

  # The format's lines: fields between tabs.
  module Wire
    ESCAPES = { '\\' => '\\\\', "\t" => '\\t', "\n" => '\\n', "\r" => '\\r' }.freeze
    PLAIN = ESCAPES.invert.freeze

    module_function

    def line(*fields)
      "#{fields.map { |field| utf8(field.to_s).gsub(/[\\\t\n\r]/, ESCAPES) }.join("\t")}\n"
    end

    def read(name)
      lines = File.read(File.join(DIR, name), encoding: Encoding::UTF_8).lines(chomp: true)
      lines.map { |line| line.split("\t", -1).map { |field| field.gsub(/\\./, PLAIN) } }
    end

    # Renamed into place, so that nobody reads half of it.
    def write(name, text)
      path = File.join(DIR, name)
      File.binwrite("#{path}.part", text)
      File.rename("#{path}.part", path)
    end

    # As RuboCop::CachedData.
    def utf8(text)
      return text if text.encoding == Encoding::UTF_8 && text.valid_encoding?
      if [Encoding::UTF_8, Encoding::BINARY].include?(text.encoding)
        return text.dup.force_encoding(Encoding::UTF_8).scrub
      end

      text.encode(Encoding::UTF_8, invalid: :replace, undef: :replace)
    end
  end

  # Ends this process and its workers when rustycop is gone, however it went. Its end of our stdin
  # closes then. A wrapper that doesn't pass stdin on never sends the first line.
  def self.end_with_parent
    Thread.new do
      if $stdin.gets == "rustycop\n"
        $stdin.read
        FileUtils.rm_rf(DIR)
        Process.kill(:KILL, 0)
      end
    end
  end

  unless RuboCop::Version::STRING == EXPECTED
    Wire.write('hello', Wire.line('version', RuboCop::Version::STRING))
    exit!(0)
  end
  end_with_parent

  JOB = Wire.read('job').group_by(&:first).transform_values { |lines| lines.map { |l| l.drop(1) } }
  # Cops of RuboCop's own, and others, that rustycop runs.
  BUILT_IN, PORTED = %w[native ported].map { |key| JOB.fetch(key, []).flatten }
  # Cops of other gems that rustycop runs: the gem, its version, and the cops.
  RELEASED = JOB.fetch('released', []).freeze
  NATIVE = (BUILT_IN + PORTED + RELEASED.flat_map { |_, _, *cops| cops }).to_h { |name| [name, true] }
  # What rustycop makes of each config, if this isn't the version that it mirrors.
  READINGS = JOB.fetch('reading', []).flatten
  SYNTAX = 'Lint/Syntax'
  REDUNDANT = 'Lint/RedundantCopDisableDirective'

  def self.job(key)
    JOB.fetch(key, [])
  end

  # Some modules have a `name` of their own.
  def self.name_of(mod)
    Module.instance_method(:name).bind(mod).call
  end

  # What has reached the terminal so far, had there been one.
  def self.printed
    $stdout.flush
    $stderr.flush
    File.read(File.join(DIR, 'output'), encoding: Encoding::UTF_8).scrub
  end

  # RuboCop's options, in place of those it parsed: rustycop has read `.rubocop` too.
  def self.options
    options = { display_suppressed: true }
    job('flag').each { |name, on| options[name.to_sym] = on == 'true' }
    job('text').each { |name, text| options[name.to_sym] = text }
    job('list').each { |name, *items| options[name.to_sym] = items }
    options[:stdin] = File.binread(File.join(DIR, 'stdin')) if JOB.key?('stdin')
    options
  end

  # Config files as they count, in place of those on disk.
  module ConfigFiles
    class << self
      attr_reader :texts

      def use(kind)
        @texts = Rustycop.job(kind).to_h
      end

      def glob(pattern)
        found = Dir.glob(pattern)
        paths = texts.keys
        paths = paths.map { |path| Pathname(path).relative_path_from(Dir.pwd).to_s } unless pattern.start_with?('/')
        more = paths.grep_v(->(path) { found.include?(path) })
        more.select! { |path| File.fnmatch?(pattern, path, File::FNM_PATHNAME | File::FNM_EXTGLOB) }
        more.empty? ? found : (found + more).sort
      end

      def install
        RuboCop::FileFinder.class_eval do
          define_method(:traverse_files_upwards) do |name, start_dir, stop_dir, &block|
            traverse_directories_upwards(start_dir, stop_dir) do |dir|
              file = dir + name
              block.call(file.to_s) if ConfigFiles.texts.key?(file.to_s) || file.exist?
            end
          end
          private :traverse_files_upwards
        end
        RuboCop::ConfigLoader.singleton_class.prepend(Loader)
        RuboCop::ConfigLoaderResolver.prepend(Resolver)
      end
    end

    Loader = Module.new do
      private

      def read_file(path)
        ConfigFiles.texts.fetch(path) { super }
      end
    end

    Resolver = Module.new do
      private

      def base_configs(path, inherit_from, file)
        parents = Array(inherit_from).compact
        parents = parents.flat_map { |f| RuboCop::PathUtil.glob?(f) ? ConfigFiles.glob(f) : [f] }
        super(path, parents, file)
      end
    end
  end

  if JOB.key?('first')
    ConfigFiles.use('first')
    ConfigFiles.install
  end

  # Where code comes from: RuboCop itself, Ruby, a gem, or the project.
  class Origins
    # RuboCop's own `lib`.
    attr_reader :rubocop

    def initialize
      stdlib = RbConfig::CONFIG.values_at('rubylibdir', 'rubyarchdir', 'sitelibdir', 'vendorlibdir')
      @rubocop = File.expand_path('../..', $LOADED_FEATURES.grep(%r{/rubocop/version\.rb\z}).first)
      @core = [@rubocop, DIR, *stdlib.compact, *needed_by('rubocop').map(&:full_gem_path)]
      @core = @core.map { |dir| "#{real(dir)}/" }.uniq
      @installed = Gem.path.map { |dir| "#{real(dir)}/" }
      @files = {}
    end

    # The file that holds code not RuboCop's or Ruby's own, if it does.
    def foreign(location)
      file = location&.first or return
      file = file[/\A\(eval at (.+):\d+\)\z/, 1] || file
      return if file.start_with?('<internal:')

      @files.fetch(file) do
        path = real(file)
        @files[file] = @core.any? { |dir| path.start_with?(dir) } ? nil : path
      end
    end

    # What the results depend on: gems by name, except that the code of RuboCop's extensions and of
    # the project is listed file by file.
    def code
      gems = Gem.loaded_specs.values
      extensions, others = gems.partition { |gem| extension?(gem) }
      roots = gems.map { |gem| "#{real(gem.full_gem_path)}/" }
      loaded = $LOADED_FEATURES.map { |file| real(file) }.grep(%r{\A/})
      loaded.reject! { |file| (@core + roots).any? { |dir| file.start_with?(dir) } }
      # Bundler loads itself from a gem that it has no specification for.
      loaded.reject! { |file| file.match?(%r{/gems/bundler-[^/]*/}) }
      [['ruby', RUBY_DESCRIPTION],
       *others.map { |gem| ['gem', gem.full_name, File.basename(gem.full_gem_path)] }.sort,
       *extensions.flat_map { |gem| files_of(gem) }, *loaded.sort.map { |file| ['code', file] }]
    end

    # What cops of others would only load once they need it, so that it is there to be looked at.
    def load_rest(mod = RuboCop, seen = {}.compare_by_identity)
      return if seen[mod]

      seen[mod] = true
      mod.constants(false).each do |name|
        next if mod.autoload?(name, false) && !foreign(mod.const_source_location(name, false))

        found = mod.const_get(name, false)
        load_rest(found, seen) if Module === found && Rustycop.name_of(found)&.start_with?('RuboCop::')
      rescue LoadError, NameError
        next # Whatever needs it says so.
      end
    end

    # Whether a cop has code outside RuboCop that may do more while it corrects than its offenses say.
    def moody?(cop)
      modules = cop.class.ancestors - RuboCop::Cop::Base.ancestors
      files = modules.filter_map { |mod| foreign(Object.const_source_location(Rustycop.name_of(mod).to_s)) }
      files.uniq.any? { |file| File.binread(file).match?(/\b(?:autocorrect\?|current_corrector)|^\s*correct(?:\(| (?!=))/) }
    rescue NameError
      true
    end

    def real(path)
      File.realpath(path)
    rescue SystemCallError
      path
    end

    private

    # A gem and the gems it needs, whatever code of theirs reaches RuboCop.
    def needed_by(name, found = [])
      gem = Gem.loaded_specs[name]
      return found if gem.nil? || found.include?(gem)

      found << gem
      gem.runtime_dependencies.each { |needed| needed_by(needed.name, found) }
      found
    end

    def extension?(gem)
      return false if @core.include?("#{real(gem.full_gem_path)}/")
      return true if gem.name.start_with?('rubocop') || !installed?(gem)

      gem.dependencies.any? { |needed| %w[rubocop rubocop-ast lint_roller].include?(needed.name) }
    end

    def installed?(gem)
      path = "#{real(gem.full_gem_path)}/"
      @installed.any? { |dir| path.start_with?(dir) } || path.start_with?(*@core)
    end

    def files_of(gem)
      kind = installed?(gem) ? 'fixed' : 'code'
      Dir[File.join(real(gem.full_gem_path), '{lib,config}/**/*.{rb,yml}')].sort.map { |file| [kind, file] }
    end
  end

  # Code outside RuboCop that changes RuboCop.
  class Patches
    # `paired` looks at what these say.
    HARMLESS = %i[autocorrect_incompatible_with].freeze
    # Goes in front of all cops, or of each. route.rs knows what it does.
    SKIPPABLE = %r{/lib/rubocop/rails/migration_file_skippable\.rb\z}.freeze
    # The first changes how Markdown is read and nothing else.
    KNOWN = Regexp.union(%r{/rubocop-md-[^/]*/}, SKIPPABLE).freeze

    def initialize(origins)
      @origins = origins
    end

    # RuboCop's cops that have another class here, or a changed one.
    def cops
      registry = RuboCop::Cop::Registry.global
      registry.names
      # Cops are loaded when needed, and one that isn't loaded yet can't have been changed.
      loaded = registry.instance_variable_get(:@cops_by_badge).select { |_, cop| cop.is_a?(Class) }
      loaded.filter_map do |badge, cop|
        elsewhere = defined_in(cop)
        next if elsewhere && !BUILT_IN.include?(badge.to_s)

        file = elsewhere || constant_in(cop) || method_in(cop) || class_method_in(cop)
        [badge.to_s, file] if file
      end + RELEASED.flat_map { |gem, version, *cops| changed_in(gem, version, cops) } + paired(loaded)
    end

    # Changes to what all cops share, as `RuboCop::Cop::Base` in `file`.
    def shared
      name_of = Module.instance_method(:name)
      modules = ObjectSpace.each_object(Module).select do |mod|
        name = name_of.bind(mod).call
        name&.start_with?('RuboCop::') && !name.start_with?('RuboCop::Formatter') &&
          !(mod.is_a?(Class) && mod < RuboCop::Cop::Base) && !defined_in(mod)
      end
      modules.filter_map do |mod|
        file = method_in(mod) || class_method_in(mod)
        [name_of.bind(mod).call, file] if file && !unused?(mod, file)
      end
    end

    # Whether RuboCop may find other files than it does by itself.
    def finder?
      mod = RuboCop::TargetFinder
      mod.ancestors.take_while { |ancestor| ancestor != Object }.any? do |owner|
        methods = owner.instance_methods(false) + owner.private_instance_methods(false)
        methods.any? { |name| @origins.foreign(owner.instance_method(name).source_location) }
      end
    end

    private

    # Cops that outside code keeps from correcting in one round with others. That matters if rustycop
    # has both: any correction of a cop that it lacks is for RuboCop, with the whole file.
    def paired(loaded)
      homes = RELEASED.filter_map { |gem, *| Gem.loaded_specs[gem] }.map { |gem| "#{@origins.real(gem.full_gem_path)}/" }
      loaded.filter_map do |badge, cop|
        next unless NATIVE[badge.to_s]

        said = own = cop.method(:autocorrect_incompatible_with)
        files = []
        while own && (file = foreign(own.source_location))
          files << file
          own = own.super_method
        end
        # What a released gem says is in rustycop's own list.
        next unless (file = files.find { |path| !path.start_with?(*homes) })

        now, before = [said, own].map { |list| list&.call.to_a }
        [badge.to_s, file] if ((now | before) - (now & before)).any? { |other| NATIVE[other.cop_name] }
      end
    end

    # Those of a gem's cops that are not as they were released. What its other modules do is for
    # all of them.
    def changed_in(gem, version, cops)
      loaded = Gem.loaded_specs[gem]
      home = loaded ? "#{@origins.real(loaded.full_gem_path)}/" : DIR
      return cops.map { |cop| [cop, home] } unless loaded && loaded.version.to_s == version

      registry = RuboCop::Cop::Registry.global
      by_class = cops.to_h { |cop| [registry.find_by_cop_name(cop), cop] }
      within(home) do
        modules = ObjectSpace.each_object(Module).select do |mod|
          name = Rustycop.name_of(mod)
          name&.start_with?('RuboCop::') && (by_class[mod] || !(mod.is_a?(Class) && mod < RuboCop::Cop::Base))
        end
        # Those of RuboCop are for `shared`, which also hears of changes that this gem makes.
        modules.select! { |mod| by_class[mod] || @origins.foreign(location_of(mod))&.start_with?(home) }
        files = modules.to_h { |mod| [mod, defined_in(mod) || constant_in(mod) || method_in(mod) || class_method_in(mod)] }
        common = files.reject { |mod, _| by_class[mod] }.values.compact.first
        missing = by_class.key?(nil) ? home : nil
        by_class.filter_map { |mod, cop| [cop, missing || common || files[mod]] if missing || common || files[mod] }
      end
    end

    # Takes code in `home` for RuboCop's.
    def within(home)
      @home = home
      yield
    ensure
      @home = nil
    end

    def foreign(location)
      file = @origins.foreign(location)
      file unless @home && file&.start_with?(@home)
    end

    def location_of(mod)
      Object.const_source_location(Rustycop.name_of(mod))
    rescue NameError
      nil
    end

    # RuboCop has an old copy of a mixin that older versions of rubocop-rails write over. That
    # changes nothing if none of RuboCop's own code uses it.
    def unused?(mod, file)
      mixin = 'EnforceSuperclass'
      gem = Gem.loaded_specs['rubocop-rails']
      return false unless gem && Rustycop.name_of(mod) == "RuboCop::Cop::#{mixin}"
      return false unless file == @origins.real("#{gem.full_gem_path}/lib/rubocop/cop/mixin/enforce_superclass.rb")

      code = Dir["#{@origins.rubocop}/**/*.rb"].grep_v(%r{/cop/mixin(?:/enforce_superclass)?\.rb\z})
      code.none? { |path| File.binread(path).include?(mixin) }
    end

    def defined_in(mod)
      foreign(location_of(mod))
    end

    def constant_in(cop)
      files = cop.constants(false).map { |name| foreign(cop.const_source_location(name, false)) }
      files.compact.first
    end

    def class_method_in(mod)
      method_in(mod.singleton_class, skip: HARMLESS)
    end

    # The file of a method that code outside RuboCop wrote into `mod`, or that stands in front of
    # RuboCop's, or that the commissioner calls.
    def method_in(mod, skip: [])
      chain = mod.ancestors.take_while { |ancestor| ![Object, Class, Module].include?(ancestor) }
      chain.each do |owner|
        # Changes there are for `shared` to find.
        break if owner == RuboCop::Cop::Base && mod != owner
        next if rubys?(owner)

        (owner.instance_methods(false) + owner.private_instance_methods(false) - skip).each do |name|
          file = foreign(owner.instance_method(name).source_location) or next
          next if file.match?(KNOWN)

          return file if owner == mod || name.match?(/\A(?:on|after)_/) || replaces?(chain, owner, name)
        end
      end
      nil
    end

    # Such as Enumerable, which other gems extend.
    def rubys?(mod)
      name = Module.instance_method(:name).bind(mod).call
      name && !name.start_with?('RuboCop::') && defined_in(mod).nil?
    end

    def replaces?(chain, owner, name)
      behind = chain.drop(chain.index(owner) + 1)
      behind.any? do |mod|
        mod.method_defined?(name, false) || mod.private_method_defined?(name, false)
      end
    end
  end

  # What Ruby made of the code outside RuboCop. rustycop reads the same code, and only trusts what
  # it reads where the two agree.
  class Classes
    # Those that cops have objects of.
    SHARED = [String, Symbol, Array, Hash, Integer, Float, NilClass, TrueClass, FalseClass, Regexp, MatchData, Range,
              Set, Comparable, Enumerable, Kernel, Object, Parser::Source::Range, Parser::Source::Buffer,
              Parser::Source::Comment, Parser::Source::Map, Parser::AST::Node, ::AST::Node].freeze

    def initialize(origins, code)
      @origins = origins
      @files = code.filter_map { |kind, file| [file, true] if %w[code fixed].include?(kind) }.to_h
      # Worked out here, as `Dependencies` extends all classes too.
      @common = [RuboCop::Cop::Base, Object].flat_map { |mod| mod.singleton_class.included_modules }
    end

    def lines
      modules = ObjectSpace.each_object(Module).filter_map { |mod| [name(mod), mod] if name(mod) }.sort_by(&:first)
      theirs = modules.select { |name, _| @files.key?(file_of(name)) }
      dirs = [File.dirname(@origins.rubocop), Gem.loaded_specs['rubocop-ast'].full_gem_path]
      dirs.map { |dir| ['source', @origins.real(dir)] } +
        theirs.flat_map { |name, mod| describe(name, mod) } + SHARED.flat_map { |mod| added(mod) }
    end

    # What depends on the version of Ruby or of a gem: the constants of files that ask for it, and a
    # table that methods ask directly.
    def constants
      found = ObjectSpace.each_object(Module).select { |mod| name(mod)&.start_with?('RuboCop::') }.flat_map do |mod|
        names = mod.constants(false).reject { |name| mod.autoload?(name, false) }
        names.select! { |name| varies?(@origins.foreign(mod.const_source_location(name, false))) }
        names.map { |name| ["#{name(mod)}::#{name}", mod.const_get(name, false)] }
      end
      table = 'Rack::Utils::SYMBOL_TO_STATUS_CODE'
      found << [table, Object.const_get(table)] if defined?(::Rack::Utils::SYMBOL_TO_STATUS_CODE)
      found.filter_map { |name, value| ['constant', name, *plain(value)] if plain(value) }.sort
    end

    # Each cop, with its class. One that no constant leads to has none.
    def of(cops)
      cops.map { |cop| ['class', cop.cop_name, *name(cop.class)] }
    end

    # What RuboCop calls on each cop for each file, besides the callbacks.
    GOVERNING = %i[callbacks_needed begin_investigation complete_investigation ready].freeze

    # What makes RuboCop's commissioner call a cop, for cops that do nothing unless it does.
    def callbacks(cops)
      plain = cops.select do |cop|
        cop.class.joining_forces.nil? && GOVERNING.all? { |name| cop.method(name).owner == RuboCop::Cop::Base }
      end
      plain.map do |cop|
        callbacks = cop.callbacks_needed.select { |name| callback?(name) }
        ['callbacks', cop.cop_name, callbacks.join(' '), *cop.class.send(:restrict_on_send)]
      end
    end

    # The cops that RuboCop only calls for a file without syntax errors.
    def need_syntax(cops)
      governing = GOVERNING - %i[callbacks_needed]
      quiet = cops.select do |cop|
        !cop.callbacks_needed.include?(:on_other_file) &&
          governing.all? { |name| cop.method(name).owner == RuboCop::Cop::Base }
      end
      [['need_syntax', *quiet.map(&:cop_name)]]
    end

    private

    VARYING = /\b(?:Enumerable\.instance_methods|Rack::Utils::SYMBOL_TO_STATUS_CODE)\b/.freeze

    def varies?(file)
      @varying ||= Hash.new { |known, path| known[path] = @files.key?(path) && File.binread(path).match?(VARYING) }
      !file.nil? && @varying[file]
    end

    # Its kind and elements, if it holds nothing but symbols and whole numbers.
    def plain(value)
      kinds = { Array => 'array', Set => 'set', Hash => 'hash' }
      return unless kinds.key?(value.class) && !(value.is_a?(Hash) && (value.default || value.default_proc))

      elements = value.to_a.flatten(1)
      return unless elements.all? { |element| element.is_a?(Symbol) || element.instance_of?(Integer) }

      [kinds[value.class], *elements.map { |element| element.is_a?(Symbol) ? ":#{element}" : element }]
    end

    FILE_CALLBACKS = %i[on_new_investigation on_investigation_end on_other_file].freeze

    # Any method with such a name counts as a callback for RuboCop, whether it is ever called or not.
    def callback?(name)
      type = name[/\A(?:on|after)_(.+)/, 1]
      FILE_CALLBACKS.include?(name) || RuboCop::Cop::Commissioner.method_defined?(:"on_#{type}")
    end

    def name(mod)
      Rustycop.name_of(mod)
    end

    def file_of(name)
      @origins.foreign(Object.const_source_location(name))
    rescue NameError
      nil
    end

    def describe(name, mod)
      # What was put in front of all cops, or of each, is for `Patches`.
      above = mod.ancestors - RuboCop::Cop::Base.ancestors
      above.reject! { |ancestor| file_of(name(ancestor).to_s)&.match?(Patches::SKIPPABLE) }
      beside = mod.singleton_class.included_modules - @common
      # Some come with another one.
      beside = beside.reject { |mod| beside.any? { |other| other < mod } }
      [['module', name, *above.map { |ancestor| name(ancestor) || '?' }],
       ['extended', name, *beside.map { |ancestor| name(ancestor) || '?' }],
       *methods_of(mod).map { |method| ['method', *method] },
       *methods_of(mod.singleton_class).map { |method| ['function', *method] }]
    end

    def methods_of(mod)
      (mod.instance_methods(false) + mod.private_instance_methods(false)).sort.filter_map do |name|
        file, line = mod.instance_method(name).source_location
        [name, @origins.real(file), line] if file && !file.match?(Patches::SKIPPABLE)
      end
    end

    # What others have added to a class of Ruby's, or changed.
    def added(mod)
      methods_of(mod).filter_map do |name, file, line|
        ['added', "#{name(mod)}##{name}", file] if @origins.foreign([file, line])
      end
    end
  end

  # What a cop's answers depend on besides the file, its config and the code: the cop gives a
  # checksum, and this notes how it came by it, so that rustycop can tell when it is still good.
  module Dependencies
    READS = %i[read binread readlines foreach].freeze
    TESTS = %i[exist? file? directory? readable?].freeze
    LISTS = %i[glob [] children entries each_child empty? exist?].freeze
    OTHERS = %i[open new popen stat lstat mtime size ftype readlink zero? empty? realpath].freeze

    class << self
      attr_reader :seen

      def watch
        @seen = []
        yield
      ensure
        @seen = nil
      end

      def note(*entry)
        @seen&.push(entry)
      end

      def expand(path)
        File.expand_path(path) if @seen
      end
    end

    FILES = Module.new do
      READS.each do |name|
        define_method(name) do |path, *rest, **options, &block|
          Dependencies.note('read', Dependencies.expand(path))
          super(path, *rest, **options, &block)
        end
      end
      TESTS.each do |name|
        define_method(name) do |path|
          super(path).tap { |found| Dependencies.note(name.to_s.chomp('?'), Dependencies.expand(path), found) }
        end
      end
      OTHERS.each do |name|
        define_method(name) do |*args, **options, &block|
          Dependencies.note('unknown')
          super(*args, **options, &block)
        end
      end
    end

    DIRS = Module.new do
      LISTS.each do |name|
        define_method(name) do |*args, **options, &block|
          plain = %i[glob []].include?(name) && args.size == 1 && args.first.is_a?(String) && options.empty?
          Dependencies.note('unknown') unless plain
          return super(*args, **options, &block) if block || !plain

          super(*args).tap { |found| Dependencies.note('glob', args.first, *found.sort) }
        end
      end
    end

    PROCESSES = Module.new do
      %i[` system spawn].each do |name|
        define_method(name) do |*args, **options|
          Dependencies.note('unknown')
          super(*args, **options)
        end
      end
    end

    def self.install
      return if @installed

      @installed = true
      [File, IO, FileTest].each { |owner| owner.singleton_class.prepend(FILES) }
      Dir.singleton_class.prepend(DIRS)
      Kernel.prepend(PROCESSES)
    end
  end

  # The cops for a file, as RuboCop's own method picks them. Only the patterns have to do with the file,
  # and most cops share theirs with others, so one of them is asked for all.
  module OnDuty
    ASKED = %i[excluded_file? relevant_file? file_name_matches_any?].freeze

    private

    def roundup_relevant_cops(source)
      # A directive may switch on more.
      return super unless source.comment_config.opt_in_cops.empty?

      # By place, as most cops are made anew for each file.
      @alike ||= cops.each_index.select { |place| enlisted?(cops[place]) }.group_by { |place| patterns(cops[place]) }
      on_duty = @alike.each_value.reject { |places| cops[places.first].excluded_file?(source.file_path) }
      on_duty.flatten.sort.map { |place| cops[place] }
    end

    def enlisted?(cop)
      cop.send(:target_satisfies_all_gem_version_requirements?) && @registry.enabled?(cop, @config) &&
        support_target_ruby_version?(cop) && support_target_rails_version?(cop)
    end

    def patterns(cop)
      return cop.cop_name unless ASKED.all? { |name| cop.method(name).owner == RuboCop::Cop::Base }

      cop.cop_config.values_at('Include', 'Exclude')
    end
  end

  # Other versions pick them in other ways.
  RuboCop::Cop::Team.prepend(OnDuty) if READINGS.empty?

  # RuboCop's runner, for a part of the cops.
  class Inspector < RuboCop::Runner
    KEPT = {} # rubocop:disable Style/MutableConstant

    # `cops` are the names to run; nil means every cop, as RuboCop alone.
    def initialize(options, store, cops)
      super(options, store)
      @cops = cops
    end

    # One that corrects, with everything kept in memory: rustycop writes the file.
    def self.correcting(options, store, mode)
      new(options.merge(autocorrect: true, safe_autocorrect: mode == 'correct', diff: true), store, nil)
    end

    # Of `text`, if there is one, in place of the file's own.
    def block(file, id = file, text = nil)
      @text = text
      return Wire.line('file', id, 'skipped') + Wire.line('end') unless needed?(file)

      Allowed.start
      offenses, (errors, warnings) = collect_problems { process_file(file) }
      lines = [Wire.line('file', id, 'inspected')]
      offenses.each { |offense| add(lines, offense) }
      Allowed.take(@fragments).each { |cop, notes| notes.each { |note| lines << Wire.line('allows', cop, *note) } }
      lines << Wire.line('source', source_of(offenses)) if @cops.nil?
      if offenses.any?(&:corrected?)
        # As bytes, whatever their encoding.
        lines << Wire.line('rewrite', @diff_sources.fetch(file).last.unpack1('H*'))
      end
      plain_messages(errors).each { |error| lines << Wire.line('error', error) }
      plain_messages(warnings).each { |warning| lines << Wire.line('warning', warning) }
      lines << Wire.line('end')
      lines.join
    end

    def enabled(config)
      registry = mobilized_cop_classes(config)
      return registry.names - registry.disabled_names(config) if registry.respond_to?(:disabled_names)

      registry.enabled(config).map(&:cop_name) # Before 1.89
    end

    def native(config)
      NATIVE.keys.grep_v(SYNTAX).filter_map { |name| RuboCop::Cop::Registry.global.find_by_cop_name(name)&.new(config, @options) }
    end

    # Whether RuboCop runs the cop for the versions of Ruby and Rails that the config names.
    def for_target?(cop, config)
      team = standby_team(config)
      %i[support_target_ruby_version? support_target_rails_version?].all? { |name| team.send(name, cop) }
    end

    # Loads the cops' classes too, once for all workers.
    def cops_for(config)
      standby_team(config).cops
    end

    private

    # RuboCop has these two since 1.92.
    unless private_method_defined?(:collect_problems)
      def collect_problems
        @errors = []
        @warnings = []
        [yield, [@errors, @warnings]]
      end

      def plain_messages(problems)
        problems.map { |problem| problem.to_s.gsub(/\e\[[\d;]*m/, '') }
      end
    end

    def add(lines, offense)
      at = offense.location
      # As `real_last_column`, which older versions lack.
      last_column = [offense.last_column, 1].max
      lines << Wire.line(
        'offense', offense.cop_name, offense.severity.name, offense.correctable?, offense.disabled?,
        known(offense, :correction_safe, true), *position(offense.line, offense.real_column, offense.last_line,
                                           last_column, at.begin_pos, at.end_pos),
        offense.message, *known(offense, :justification, nil)
      )
      lines << Wire.line('corrected', at.source_line) if offense.corrected?
      known(offense, :corrections, []).each do |edit|
        range = Parser::Source::Range.new(at.source_buffer, edit.begin_pos, edit.end_pos)
        last_column = range.last_column.zero? ? 1 : range.last_column
        lines << Wire.line('edit', *position(range.line, range.column + 1, range.last_line, last_column,
                                             edit.begin_pos, edit.end_pos), edit.replacement)
      end
    end

    # Only formats that older versions lack print what they can't tell.
    def known(offense, what, otherwise)
      offense.respond_to?(what) ? offense.public_send(what) : otherwise
    end

    def position(*numbers)
      numbers
    end

    def source_of(offenses)
      located = offenses.reject(&:corrected?).map(&:location).grep(Parser::Source::Range).first
      located ? located.source_buffer.source : ''
    end

    # Parsing costs the most, so a file that no cop looks at is not parsed.
    def needed?(file)
      return true if @cops.nil? || READINGS.any?

      team = standby_team(@config_store.for_file(file))
      return true if team.cops.any? { |cop| cop.cop_name != SYNTAX && !cop.excluded_file?(file) }

      (@text || @options[:stdin] || File.binread(file)).b.match?(/rubocop\s*:\s*(?:enable|push|next)/)
    end

    # Only the team is smaller. Cops ask the registry about each other, so that stays whole.
    def assemble_team(config)
      cops = mobilized_cop_classes(config)
      cops = part_of(cops) if @cops
      team = RuboCop::Cop::Team.mobilize(cops, config, @options)
      # RuboCop has one cop of this kind for all files of a config, and here are more teams.
      team.cops.map! do |cop|
        next cop unless cop.class.support_multiple_source?

        KEPT[[config.object_id, @options.object_id, cop.class]] ||= cop
      end
      team
    end

    def part_of(cops)
      return cops.filter_by_badge(@options) { |badge| @cops.call(badge.to_s) } if cops.respond_to?(:filter_by_badge)

      RuboCop::Cop::Registry.new(cops.select { |cop| @cops.call(cop.cop_name) }, @options)
    end

    def extract_ruby_sources(source)
      super.tap { |fragments| @fragments = fragments.size }
    end

    def get_processed_source(file, *rest, **options)
      @text ? super(file, nil, source: @text) : super
    end

    def check_for_redundant_disables?(source)
      @cops.nil? && super
    end

    def cached_run?
      false
    end
  end

  # One run, from the loaded config to the last result.
  class Session
    def initialize(options, store)
      @options = options
      @store = store
      @inspectors = {}
    end

    def run
      hello
      File.open(File.join(DIR, 'results'), 'wb') do |results|
        1.step do |round|
          files = work(round)
          break if files.empty?

          inspect(files, results)
        end
      end
    end

    private

    def work(round)
      name = "work#{round}"
      sleep(0.005) until File.exist?(File.join(DIR, name))
      lines = Wire.read(name)
      @serial = lines.reject! { |line| line == ['serial'] }
      lines.map do |mode, path, *cops|
        next [inspector(mode, cops), path] unless mode == 'version'

        file, text, mode, *cops = cops
        [inspector(mode, cops), file, path, text]
      end
    end

    def inspector(mode, cops = [])
      if mode.start_with?('correct')
        return @inspectors[mode] ||= Inspector.correcting(@options, @store, mode)
      end

      wanted =
        case mode
        when 'share' then ->(name) { name == SYNTAX || (name != REDUNDANT && !NATIVE.key?(name)) }
        when 'some' then ->(name) { name == SYNTAX || cops.include?(name) }
        end
      @inspectors[[mode, cops]] ||= Inspector.new(@options, @store, wanted)
    end

    def inspect(files, results)
      files.each { |inspector, path| inspector.cops_for(@store.for_file(path)) }
      write = lambda do |_, _, block|
        results.write(block)
        results.flush
      end
      count = @serial || files.one? ? 0 : JOB['workers']&.dig(0, 0)&.to_i
      Parallel.each(files, finish: write, **{ in_processes: count }.compact) { |inspector, *file| inspector.block(*file) }
      results.write(Wire.line('done'))
      results.flush
    end

    def hello
      if JOB.key?('first')
        Rustycop.job('loads_first').each { |file,| @store.for_file(file) }
        ConfigFiles.use('late')
      end
      configs = Rustycop.job('config').map { |file,| @store.for_file(file) }
      lines = [['version', RuboCop::Version::STRING]]
      origins = Origins.new
      # Loaded first, because a cop's file may change other code.
      configs.each { |config| inspector('share').cops_for(config) }
      origins.load_rest
      patches = Patches.new(origins)
      code = origins.code
      return if still?(code)

      lines.concat(code)
      patches.cops.each do |cop, file|
        lines << ['changed', cop, file]
        # RuboCop's version is the one that counts.
        NATIVE.delete(cop)
      end
      @inspectors.clear
      patches.shared.each { |name, file| lines << ['patched', name, file] }
      custom = RuboCop::Runner.ruby_extractors.size > 1 || RuboCop::Runner.ruby_extractors.any? do |extractor|
        !extractor.is_a?(Proc) || origins.foreign(extractor.source_location)
      end
      lines << ['patched', 'RuboCop::Runner.ruby_extractors', ''] if custom
      find_targets(lines, configs) if patches.finder? || READINGS.any?
      # Only a todo file takes the notes, and RuboCop writes its own in other versions.
      Allowed.install if READINGS.empty?
      configs.each { |config| describe(config, origins, lines) }
      if READINGS.empty?
        classes = Classes.new(origins, code)
        cops = configs.flat_map { |config| inspector('share').cops_for(config) }.uniq(&:cop_name)
        lines.concat(classes.of(cops), classes.callbacks(cops), classes.need_syntax(cops),
                     classes.constants, classes.lines)
      else
        configs.zip(READINGS) { |config, reading| compare(config, reading, lines) }
        lines << ['notice', Rustycop.printed]
      end
      lines << ['parallel_with', *RuboCop::CLI::DEFAULT_PARALLEL_OPTIONS]
      lines << ['registry', *RuboCop::Cop::Registry.global.names]
      Wire.write('hello', lines.map { |fields| Wire.line(*fields) }.join)
    end

    # Says the same again if the code is the same: working it out takes longer than loading RuboCop.
    # rustycop has seen that the files are.
    def still?(code)
      return false unless File.exist?(File.join(DIR, 'known'))

      # Few of its many lines are about this.
      known = File.foreach(File.join(DIR, 'known'), encoding: Encoding::UTF_8).grep(/\A(?:ruby|gem|code|fixed|changed)\t/)
      changed, known = known.partition { |line| line.start_with?('changed') }
      return false unless known == code.map { |fields| Wire.line(*fields) }

      changed.each { |line| NATIVE.delete(line.split("\t")[1]) }
      @inspectors.clear
      Allowed.install if READINGS.empty?
      FileUtils.mv(File.join(DIR, 'known'), File.join(DIR, 'hello'))
      true
    end

    def describe(config, origins, lines)
      cops = inspector('share').cops_for(config)
      lines << ['config', *inspector('share').enabled(config)]
      # Since RuboCop 1.65.
      asking = cops.map(&:class).select { |cop| cop.respond_to?(:gem_requirements) }
      lines << ['needs', *asking.flat_map { |cop| cop.gem_requirements.keys }.uniq.sort]
      cops.each do |cop|
        lines << ['corrects', cop.cop_name, *(cop.class.new.safe_autocorrect? if cop.correctable?)]
        lines << ['moody', cop.cop_name] if cop.correctable? && origins.moody?(cop)
        # RuboCop's own cops only ask for the project index, which rustycop leaves to RuboCop.
        next unless origins.foreign(cop.method(:external_dependency_checksum).source_location)

        Dependencies.install
        checksum = nil
        seen = Dependencies.watch do
          checksum = cop.external_dependency_checksum
          Dependencies.seen
        end
        lines << ['external', cop.cop_name, *checksum]
        seen << ['unknown'] if seen.empty?
        seen.uniq.each { |entry| lines << ['depends', *entry] }
      end
    end

    # Names what rustycop reads in another way than this version.
    def compare(config, reading, lines)
      names = RuboCop::Cop::Registry.global.names
      ours = { 'targets' => "#{config.target_ruby_version} #{config.target_rails_version}",
               'AllCops' => config.for_all_cops }
      names.each { |name| ours[name] = config.for_badge(RuboCop::Cop::Badge.parse(name)).to_h }
      ours = YAML.unsafe_load(ours.to_yaml)
      YAML.unsafe_load(reading).each do |name, settings|
        lines << ['misread', name] unless settings == ours[name]
      end
    end

    def find_targets(lines, configs)
      lines << ['finder']
      mode = @options[:only_recognized_file_types] ? :only_recognized_file_types : :all_file_types
      paths = Rustycop.job('path').flatten
      files = RuboCop::TargetFinder.new(@store, @options).find(paths, mode)
      return files.each { |file| lines << ['target', File.expand_path(file)] } if READINGS.empty?

      native = {}.compare_by_identity
      configs.each do |config|
        native[config] = enabled_native(config).map { |cop| [cop, inspector('share').for_target?(cop, config)] }
      end
      files.each do |file|
        config = @store.for_file(file)
        excluding = native.fetch(config, []).select { |cop, is_for_target| !is_for_target || cop.excluded_file?(file) }
        lines << ['target', File.expand_path(file), configs.index { |c| c.equal?(config) },
                  *excluding.map { |cop, _| cop.cop_name }.sort]
      end
    end

    def enabled_native(config)
      enabled = inspector('share').enabled(config)
      inspector('share').native(config).select { |cop| enabled.include?(cop.cop_name) }
    end
  end

  # rustycop adds names and links to messages itself.
  RuboCop::Cop::MessageAnnotator.prepend(Module.new do
    def annotate(message)
      message
    end
  end)

  RuboCop::CLI.prepend(Module.new do
    private

    def act_on_options
      @options.replace(Rustycop.options)
      super
      report_pending_cops if READINGS.any?
      Session.new(@options, @config_store).run
      raise RuboCop::CLI::Finished
    end
  end)
end
