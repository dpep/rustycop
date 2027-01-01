# frozen_string_literal: true

require "fileutils"
require "json"
require "rubocop"
require "stringio"
require "yaml"
require_relative "../record/shared"

# The comparison cannot be made, so it must not look like a match.
class Broken < StandardError; end

# One file to lint. `config` has the options of every cop by name, as fixtures write them.
Sample = Struct.new(:source, :file, :ruby, :config) do
  def options = [ruby, config]
end

# What both sides said of a sample. `skipped` says why there is nothing to compare.
Answer = Struct.new(:sample, :theirs, :ours, :skipped) do
  def died? = ours == Comparison::DIED["errors"]
  def differs? = skipped.nil? && theirs != ours
  def missing = theirs - ours
  def extra = ours - theirs
end

# Runs RuboCop and rustycop as their command lines do, one cop at a time, on files in `dir`.
# RuboCop remembers the directory it runs in: a process can use only one.
class Comparison
  SYNTAX = "Lint/Syntax"
  OUTPUT = 100_000_000
  DIED = { "offenses" => [], "errors" => ["rustycop crashed or did not end"] }.freeze

  def initialize(binary, dir)
    @binary = binary
    @dir = dir
    @runs = 0
  end

  # Answers in the order of the samples, `nil` where RuboCop refuses the options.
  def call(cop, samples, until_death: false)
    answers = {}.compare_by_identity
    samples.group_by(&:options).each_value do |same|
      same.each_slice(1000) { |group| run(cop, group, until_death).each { |answer| answers[answer.sample] = answer } }
    end
    samples.map { |sample| answers[sample] }
  end

  private

  def run(cop, samples, until_death)
    name = "#{cop.tr("/", "-")}.#{@runs += 1}"
    config = File.join(@dir, "#{name}.yml")
    File.write(config, yaml(samples.first, cop))
    paths = samples.each_with_index.to_h do |sample, i|
      path = File.join(name, i.to_s, sample.file || "a.rb")
      FileUtils.mkdir_p(File.dirname(File.join(@dir, path)))
      File.binwrite(File.join(@dir, path), sample.source)
      [path, sample]
    end
    arguments = ["--only", cop, "--config", config, "--cache", "false", "--format", "json"]
    theirs = rubocop([*arguments, *paths.keys], "#{name}.json") or return []
    ours = rustycop([*arguments, "--no-fallback"], paths.keys, until_death:)
    unless [theirs, ours].all? { |said| said.keys.sort == paths.keys.sort }
      raise Broken, "#{cop}: of #{paths.size} files, RuboCop inspected #{theirs.size} and rustycop #{ours.size}"
    end

    theirs.filter_map { |path, said| answer(paths.fetch(path), said, ours[path]) if ours[path] }
  ensure
    FileUtils.rm_rf([File.join(@dir, name), config, File.join(@dir, "#{name}.json")])
  end

  def yaml(sample, cop)
    # Specs write styles as symbols, which a file of options can't.
    config = Recording.decode(sample.config).transform_values do |options|
      options.transform_values { |value| value.is_a?(Symbol) ? value.to_s : value }
    end
    config["AllCops"] = { "TargetRubyVersion" => sample.ruby.to_f, "SuggestExtensions" => false, "NewCops" => "disable",
                          **config.fetch("AllCops", {}) }
    config[cop] = { "Enabled" => true, **config.fetch(cop, {}) }
    YAML.dump(config)
  end

  def answer(sample, theirs, ours)
    rejected = [theirs, ours].count { |said| syntax?(said) }
    skipped = if theirs["errors"] then :raised
              elsif ours["left"] then :left
              # Below 3.3 RuboCop has another parser, which takes and rejects other code.
              elsif rejected == 2 || (rejected == 1 && sample.ruby.to_f < 3.3) then :unparsed
              end
    Answer.new(sample, *[theirs, ours].map { |said| said["offenses"] + said.fetch("errors", []) }, skipped)
  end

  def syntax?(said) = said["offenses"].any? { |offense| offense["cop_name"] == SYNTAX }

  # By path; `nil` if it refuses the config. Runs in this process, which spares its start.
  def rubocop(arguments, report)
    status, errors = in_dir { RuboCop::CLI.new.run([*arguments, "--out", report]) }
    raised = errors.scan(/^An error occurred while \S+ cop was inspecting (.*?)(?::\d+:\d+)?\.$/).flatten
    return if status == 2 && raised.empty?

    files = JSON.parse(File.read(File.join(@dir, report)))["files"].to_h { |file| [file["path"], file.slice("offenses")] }
    raised.each { |path| files.fetch(path.delete_prefix("#{@dir}/"))["errors"] = ["raised"] }
    files
  end

  def in_dir
    streams = [$stdout, $stderr]
    $stdout = StringIO.new
    $stderr = StringIO.new
    status = Dir.chdir(@dir) { yield }
    [status, $stderr.string]
  ensure
    $stdout, $stderr = streams
  end

  # By path. If it dies, each file is tried alone: those it dies on have that for an answer.
  # With `until_death` they are tried alone from the start, and it is `nil` for those after one.
  def rustycop(arguments, paths, until_death:)
    said = limited([*arguments, *paths], 2 + (paths.size / 200)) unless until_death
    return said if said

    died = false
    alone = paths.to_h do |path|
      next [path, nil] if died && until_death

      said = limited([*arguments, path], 1)
      died ||= said.nil?
      [path, said ? said[path] : DIED]
    end
    raise Broken, "rustycop crashes on #{paths.size} files together, and on none alone" unless died || until_death

    alone
  end

  # `nil` if it crashes, or uses more than these seconds of CPU or writes without end.
  def limited(arguments, seconds)
    out, err = %w[out err].map { |name| File.join(@dir, "#{Process.pid}.#{name}") }
    limits = { rlimit_cpu: seconds, rlimit_fsize: OUTPUT }
    Process.wait(Process.spawn(@binary, *arguments, chdir: @dir, out:, err:, **limits))
    return if $?.signaled? || $?.exitstatus > 2 || File.size(out) >= OUTPUT

    # Files that are RuboCop's are named with the reason, once for each cop or for all.
    left = File.read(err).scan(/^  (.+?): /).flatten.to_set
    JSON.parse(File.read(out))["files"].to_h do |file|
      said = file.slice("offenses", "errors")
      [file["path"], left.include?(file["path"]) ? said.merge("left" => true) : said]
    end
  rescue JSON::ParserError
    raise Broken, "rustycop printed no report (#{$?}): #{File.read(err)[0, 1000]}"
  end
end
