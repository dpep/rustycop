# Records what RuboCop makes of scenarios.yml, as expected.txt:
#   bundle exec ruby tests/config/record.rb scenarios > tests/config/expected.txt
# or of a project, for the corpus comparison:
#   bundle exec ruby tests/config/record.rb project DIR FILE...
# The format is matched by src/config/tests.rs.
require 'rubocop'
require 'tmpdir'
require 'fileutils'
require 'stringio'

class Report
  include RuboCop

  def initialize(root, options)
    @root = root
    @options = options
  end

  def run(config, files)
    RuboCop::ConfigLoader.ignore_parent_exclusion = @options[:ignore_parent_exclusion]
    RuboCop::ConfigLoader.ignore_unrecognized_cops = @options[:ignore_unrecognized_cops]
    RuboCop::ConfigLoader.disable_pending_cops = @options[:disable_pending_cops]
    RuboCop::ConfigLoader.enable_pending_cops = @options[:enable_pending_cops]
    RuboCop::ConfigLoader.enabled_by_default = @options[:enable_all_cops]
    RuboCop::ConfigLoader.disabled_by_default = @options[:disable_all_cops]
    RuboCop::ConfigLoader.preview = @options[:preview]
    store = RuboCop::ConfigStore.new
    store.apply_options!({ config: config }.compact.merge(@options))
    store.for_pwd
    files.each { |file| describe(store.for_file(File.join(@root, file)), file) }
  rescue StandardError, LoadError => e
    prefix = e.is_a?(RuboCop::Error) && !e.is_a?(RuboCop::ConfigNotFoundError) ? 'Error: ' : ''
    say "error #{(prefix + e.message).gsub("\n", '\n')}"
  end

  def say(line)
    puts line.gsub(@root, '@')
  end

  def describe(config, file)
    say "file #{file}"
    say "config #{File.expand_path(config.loaded_path).sub(%r{.*/config/default.yml}, 'config/default.yml')}"
    describe_settings(config) if (@seen ||= {}.compare_by_identity)[config].nil?
    @seen[config] = true
    registry = mobilized(config)
    all = RuboCop::Cop::Registry.global
    default = RuboCop::ConfigLoader.default_configuration
    path = File.join(@root, file)
    team = RuboCop::Cop::Registry.new(registry.cops, @options).enabled(config)
    usual = all.names.select { |name| default[name] && default[name]['Enabled'] == true }
    on = team.map(&:cop_name)
    say "on #{(on - usual).sort.join(' ')}"
    say "off #{(usual - on).sort.join(' ')}"
    runs = team.select { |klass| runs_on?(klass.new(config, @options), path, config.target_ruby_version) }
    say "skips #{(on - runs.map(&:cop_name)).sort.join(' ')}"
  end

  def describe_settings(config)
    say "ruby #{config.target_ruby_version} rails #{config.target_rails_version}"
    default = RuboCop::ConfigLoader.default_configuration
    config.for_all_cops.each do |key, value|
      say "AllCops/#{key} #{value.inspect}" unless RuboCop::ConfigLoader.default_configuration['AllCops'][key] == value
    end
    all = RuboCop::Cop::Registry.global
    all.names.sort.each do |name|
      badge = RuboCop::Cop::Badge.parse(name)
      mine = config.for_badge(badge)
      base = default[name] || {}
      changed = mine.reject { |key, value| base.key?(key) && base[key] == value }
      gone = base.keys - mine.keys - ["Preview"]
      say "cop #{name} #{changed.sort.to_h.inspect}#{" without #{gone.sort}" if gone.any?}" if changed.any? || gone.any?
    end
  end

  # A plugin cop's own version limits are only in its Ruby code, and it is
  # RuboCop that runs it, so only its paths count here.
  def runs_on?(cop, path, ruby)
    klass = cop.class
    unless core?(cop.name)
      klass = nil
      cop.define_singleton_method(:target_satisfies_all_gem_version_requirements?) { true }
    end
    return false unless cop.relevant_file?(path)

    !klass.respond_to?(:support_target_ruby_version?) || klass.support_target_ruby_version?(ruby)
  end

  def core?(name)
    @core ||= YAML.unsafe_load_file(RuboCop::ConfigLoader::DEFAULT_FILE)
    @core.key?(name)
  end

  def mobilized(config)
    runner = RuboCop::Runner.new(@options, nil)
    runner.send(:mobilized_cop_classes, config)
  end
end

def in_fresh_process
  reader, writer = IO.pipe
  pid = fork do
    reader.close
    $stdout.reopen(writer)
    errors = StringIO.new
    $stderr = errors
    root = yield
    text = errors.string.gsub(root, '@').gsub(/\e\[\d*m/, '')
    text.each_line(chomp: true) { |line| puts "stderr #{line}" }
    $stdout.flush
    exit!(0)
  end
  writer.close
  output = reader.read
  Process.wait(pid)
  output
end

Rainbow.enabled = false
ENV.delete('RUBOCOP_TARGET_RUBY_VERSION')
case ARGV.shift
when 'scenarios'
  YAML.safe_load_file(File.join(__dir__, 'scenarios.yml')).each do |name, scenario|
    puts "== #{name}"
    temporary = Dir.mktmpdir(nil, '/tmp')
    print(in_fresh_process do
      root = File.join(File.realpath(temporary), 'project')
      (scenario['files'] || {}).each do |path, text|
        FileUtils.mkdir_p(File.dirname(File.join(root, path)))
        File.write(File.join(root, path), text)
      end
      FileUtils.mkdir_p(File.join(root, scenario['cwd'] || '.'))
      Dir.chdir(File.join(root, scenario['cwd'] || '.'))
      ENV['HOME'] = File.join(root, 'home')
      ENV.delete('XDG_CONFIG_HOME')
      (scenario['env'] || {}).each { |key, value| ENV[key] = value.gsub('@', root) }
      options = (scenario['options'] || {}).transform_keys(&:to_sym)
      Report.new(root, options).run(scenario['config'], scenario['show'])
      root
    end)
    FileUtils.remove_entry(temporary)
  end
when 'project'
  root = File.realpath(ARGV.shift)
  Dir.chdir(root)
  print(in_fresh_process do
    Report.new(root, {}).run(nil, ARGV)
    root
  end)
end
