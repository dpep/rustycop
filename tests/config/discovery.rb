# Records the files RuboCop finds for discovery.yml:
#   bundle exec ruby tests/config/discovery.rb > tests/config/discovery.expected.yml
require 'rubocop'
require 'tmpdir'
require 'fileutils'

def build(root, scenario)
  scenario['files'].each do |path, text|
    FileUtils.mkdir_p(File.dirname(File.join(root, path)))
    File.write(File.join(root, path), text)
  end
  (scenario['links'] || {}).each { |link, target| File.symlink(target, File.join(root, link)) }
  chmod(0, root, scenario)
end

def chmod(mode, root, scenario)
  dirs = (scenario['closed'] || []).map { |dir| File.join(root, dir) }
  File.chmod(mode, *dirs.sort) unless dirs.empty?
end

def find(args)
  RuboCop::PathUtil.reset_pwd
  RuboCop::ConfigLoader.reset_root_level rescue nil
  RuboCop::ConfigFinder.project_root = nil rescue nil
  options, paths = RuboCop::Options.new.parse(args)
  RuboCop::ConfigLoader.ignore_parent_exclusion = options[:ignore_parent_exclusion]
  RuboCop::ConfigLoader.default_configuration = nil
  mode = options[:only_recognized_file_types] ? :only_recognized_file_types : :all_file_types
  RuboCop::TargetFinder.new(RuboCop::ConfigStore.new, options).find(paths, mode)
end

recorded = YAML.safe_load_file(File.join(__dir__, 'discovery.yml')).transform_values do |scenario|
  Dir.mktmpdir(nil, '/tmp') do |dir|
    root = File.realpath(dir)
    build(root, scenario)
    Dir.chdir(File.join(root, scenario['cwd'] || '.')) do
      scenario['runs'].map { |args| [args.join(' '), *find(args).map { |f| f.delete_prefix("#{root}/") }] }
    end
  ensure
    chmod(0o700, root, scenario)
  end
end
puts '# Recorded by discovery.rb', recorded.to_yaml(line_width: -1)
