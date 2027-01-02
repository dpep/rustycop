# frozen_string_literal: true

require "fileutils"
require "open3"
require "parallel"
require "rbconfig"
require "tmpdir"
require_relative "examples"
require_relative "shrinker"

class Command
  ROOT = File.expand_path("../..", __dir__)
  OURS = File.join(ROOT, "tests/fixtures/ours")
  REFERENCE = "1.93.0"

  USAGE = <<~TEXT
    Compare rustycop with RuboCop 1.93.0 on code made from the recorded examples of a cop.

    usage: bundle exec script/fuzz.rb [COP ...] [options]

    Each cop, by default every native one, is run alone on --count files: its examples from
    tests/fixtures/rubocop and ours, changed and combined at random, with the options that they
    were recorded with. Offenses must be the same in every field that `--format json` prints,
    corrections included, and so must the files that `-A` writes. Differences are made small before they are printed.

    The same seed, cop and count give the same files. Build first: a copy of
    target/release/rustycop is run as it is.

    "options" counts the sets of options with offenses, of those tried. "compared" leaves out
    what doesn't parse, files on which RuboCop's own cop raised an error, and those that rustycop
    leaves to RuboCop.
  TEXT
  AFTER = <<~TEXT

    Exit status: 0 all match, 1 something differs, 2 the comparison could not be made, 3 no difference,
    but RuboCop found no offense for a cop, so nothing is shown for it.
  TEXT

  # These look like a space, but are letters to Ruby.
  WIDE_SPACE = /[[:space:]&&[^\x00-\x7f]]/

  # Enough for a named cop, and for each in a pass over all of them.
  NAMED, ALL = 10_000, 1000

  # `rejected` counts those of `differing` that only RuboCop's parser rejects.
  Result = Struct.new(:cop, :counts, :differing, :shown, :rejected) do
    def differs?(allow_rejected) = differing > (allow_rejected ? rejected : 0)
  end

  def initialize(argv)
    @seed = 1
    @examples = 3
    @jobs = 2
    @binary = File.join(ROOT, "target/release/rustycop")
    @cops = parser.parse(argv)
    @count ||= @cops.empty? ? ALL : NAMED
  end

  def call
    check_versions
    cops = chosen
    results = Dir.mktmpdir("fuzz") do |dir|
      dir = File.realpath(dir)
      # A copy, so that a build can go on meanwhile.
      @binary = File.join(dir, "rustycop").tap { |copy| FileUtils.cp(@binary, copy) }
      Parallel.map(cops, in_processes: [@jobs, cops.size].min) { |cop| fuzz(cop, dir).tap { |result| progress(result, cops) } }
    end
    report(results)
  end

  private

  def parser
    OptionParser.new(USAGE) do |options|
      options.separator ""
      options.on("--count N", Integer, "files for each cop (#{NAMED}, or #{ALL} without COP)") { |n| @count = n }
      options.on("--seed N", Integer, "(#{@seed})") { |n| @seed = n }
      options.on("--examples N", Integer, "differences to show for each cop (#{@examples})") { |n| @examples = n }
      options.on("--directives", "disable the cop on some lines, and compare what is suppressed",
                 "and which directives are redundant, instead of corrected files") { @directives = true }
      options.on("--keep", "add those to tests/fixtures/ours, and record what RuboCop says of them") { @keep = true }
      options.on("--allow-silent", "a cop without offenses is no failure") { @allow_silent = true }
      options.on("--allow-rejected", "code that only RuboCop's parser rejects is no failure, but shown") { @allow_rejected = true }
      options.on("--jobs N", Integer, "cops at a time (#{@jobs})") { |n| @jobs = n }
      options.on("--binary PATH", "(target/release/rustycop)") { |path| @binary = File.expand_path(path) }
      options.separator AFTER
    end
  end

  def check_versions
    version = RuboCop::Version::STRING
    raise Broken, "this is RuboCop #{version}, not #{REFERENCE}" unless version == REFERENCE
    raise Broken, "--count, --examples and --jobs start at 1" unless [@count, @examples, @jobs].all?(&:positive?)
    raise Broken, "no binary at #{@binary}; build it with `cargo build --release`" unless File.executable?(@binary)

    sources = Dir[File.join(ROOT, "src/**/*"), File.join(ROOT, "Cargo.{toml,lock}")]
    newer = sources.select { |path| File.file?(path) }.find { |path| File.mtime(path) > File.mtime(@binary) }
    raise Broken, "#{newer.delete_prefix("#{ROOT}/")} is newer than the binary; build it with `cargo build --release`" if newer
  end

  def chosen
    native = Examples.native
    raise Broken, "no native cops in src/cops" if native.empty?
    return native if @cops.empty?

    unknown = @cops - native
    raise Broken, "not a native cop: #{unknown.join(", ")}" if unknown.any?

    @cops.uniq
  end

  def fuzz(cop, dir)
    comparison = Comparison.new(@binary, dir, directives: @directives)
    answers = comparison.call(cop, Examples.new(cop).samples(@count, @seed, directives: @directives))
    compared = answers.compact.reject(&:skipped)
    firing = compared.select { |answer| answer.theirs.any? { |offense| offense["cop_name"] == cop } }
    counts = {
      files: answers.size, refused: answers.count(&:nil?), parse: answers.compact.count { |answer| answer.skipped != :unparsed }, compared: compared.size,
      left: answers.compact.count { |answer| answer.skipped == :left },
      options: compared.map { |answer| answer.sample.config }.uniq.size, firing: firing.map { |answer| answer.sample.config }.uniq.size,
      offenses: firing.sum { |answer| answer.theirs.count { |offense| offense["cop_name"] == cop } }
    }
    differing = compared.select(&:differs?)
    Result.new(cop, counts, differing.size, shrink(Shrinker.new(comparison, cop), differing), differing.count(&:rejected?))
  end

  # The smallest of each kind of difference first, as one bug often has many files.
  def shrink(shrinker, differing)
    differing = differing.sort_by { |answer| [answer.rejected? ? 1 : 0, answer.sample.source.bytesize] }
    first = differing.uniq { |answer| Shrinker.kinds(answer) }
    (first + (differing - first)).first(@examples).map { |answer| shrinker.call(answer.sample) || answer }.uniq(&:sample)
  end

  def progress(result, cops)
    warn "#{cops.index(result.cop) + 1}/#{cops.size} #{result.cop}: #{result.differing} differ" if cops.size > 1
  end

  def report(results)
    row = "%-45s %6s %6s %8s %8s %8s %7s"
    puts format(row, "cop", "files", "parse", "compared", "options", "offenses", "differ")
    results.each do |result|
      counts = result.counts
      puts format(row, result.cop, *counts.values_at(:files, :parse, :compared), counts.values_at(:firing, :options).join("/"),
                  counts[:offenses], result.differing)
    end
    wrong = results.select { |result| result.differing.positive? }
    failed = wrong.select { |result| result.differs?(@allow_rejected) }
    wrong.each { |result| result.shown.each { |answer| show(result.cop, answer) } }
    wrong.each { |result| keep(result.cop, result.shown) } if @keep
    left = results.select { |result| result.counts[:left].positive? }
    left.each { |result| puts "", "#{result.cop}: rustycop leaves #{result.counts[:left]} files to RuboCop" }
    refused = results.select { |result| result.counts[:refused].positive? }
    refused.each { |result| puts "", "#{result.cop}: RuboCop refuses the options of #{result.counts[:refused]} files" }
    silent = results.select { |result| result.counts[:offenses].zero? }.map(&:cop)
    puts "", "Without an offense from RuboCop, so not shown to match: #{silent.join(", ")}" if silent.any?
    puts "", "fuzz: seed #{@seed}, #{results.sum { |result| result.counts[:compared] }} files compared, " \
             "#{results.sum { |result| result.counts[:offenses] }} offenses; #{wrong.size} of #{results.size} cops differ, " \
             "#{wrong.count { |result| !result.differs?(true) }} of them only in code that RuboCop's parser rejects, " \
             "#{silent.size} without offenses"
    return 1 if failed.any?

    silent.any? && !@allow_silent ? 3 : 0
  end

  def show(cop, answer)
    puts "", "#{cop}:", example(cop, answer.sample).gsub(/^(?=.)/, "    ")
    answer.missing.each { |offense| puts "  RuboCop:  #{describe(offense)}" }
    answer.extra.each { |offense| puts "  rustycop: #{describe(offense)}" }
    puts "  The same offenses in another order, or not as often." if (answer.missing + answer.extra).empty?
  end

  def describe(offense)
    return offense unless offense.is_a?(Hash)

    at = offense["location"].values_at("start_line", "start_column", "last_line", "last_column")
    edits = offense.dig("correction", "edits")&.map { |edit| "#{edit["begin_pos"]}..#{edit["end_pos"]}=#{edit["replacement"].inspect}" }
    text = format("%d:%d-%d:%d", *at) + " #{offense["severity"]}: #{offense["message"]} correctable=#{offense["correctable"]}"
    edits ? "#{text} #{edits.join(" ")}" : text
  end

  # As tests/fixtures/ours has it.
  def example(cop, sample)
    head = {}
    head["ruby"] = sample.ruby unless sample.ruby == Examples::RUBY
    head["file"] = sample.file if sample.file
    head["config"] = sample.config[cop] if sample.config.key?(cop)
    others = sample.config.except(cop)
    head["others"] = others unless others.empty?
    source = sample.source
    plain = source.end_with?("\n") && !source.match?(/[^\n[:print:]]|[ \t]$|^#---|\uFEFF|#{WIDE_SPACE}/o)
    head["source"] = source unless plain
    json = JSON.generate(head).gsub(WIDE_SPACE) { |space| format("\\u%04x", space.ord) }
    "#---#{" #{json}" unless head.empty?}\n#{source if plain}"
  end

  def keep(cop, answers)
    path = File.join(OURS, "#{cop}.rb")
    FileUtils.mkdir_p(File.dirname(path))
    before = File.exist?(path) ? File.read(path) : ""
    answers = answers.reject { |answer| before.include?(example(cop, answer.sample)) }
    File.write(path, before + answers.map { |answer| example(cop, answer.sample) }.join)
    said, status = Open3.capture2e(RbConfig.ruby, File.join(ROOT, "script/record/ours.rb"), OURS)
    unless status.success?
      before.empty? ? File.delete(path) : File.write(path, before)
      raise Broken, "RuboCop could not record the examples of #{cop}: #{said}"
    end
    puts "", "Added #{answers.size} to #{path.delete_prefix("#{ROOT}/")}"
    recorded = JSON.parse(File.read(File.join(OURS, "#{cop}.json")))["examples"].last(answers.size)
    answers.zip(recorded) do |answer, fixture|
      next if answer.theirs.map { |offense| offense["message"] } == fixture["offenses"].map { |offense| offense["message"] }

      puts "RuboCop answers otherwise to #{fixture["spec"]}: a fixture lacks the defaults of other cops. Name them in `others`."
    end
  end
end
