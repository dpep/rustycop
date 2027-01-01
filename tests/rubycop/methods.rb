def answer = add(1) + add(1, 5)
def add(a, b = a + 1)
  a + b
end

def answer = [all(1), all(1, 2), all(1, 2, 3, 4)]
def all(a, b = :b, *rest) = [a, b, rest]

def answer = [pick(1, 2), pick(1, 2, 3), pick(1, 2, 3, 4, 5)]
def pick(a, b = :b, *rest, c) = [a, b, rest, c]

def answer = [named(1, to: 2), named(1, to: 2, by: 3), named(1, by: 4, to: 5, a: 6)]
def named(from, to:, by: from + to, **rest) = [from, to, by, rest.to_a]

def answer = [last(a: 1).to_a, last({ a: 1 }).to_a, last('a' => 1).to_a]
def last(options) = options

def answer = [with({ a: 1 }).to_a, with(a: 1).to_a]
def with(options = {}, **rest) = [options.size, rest.size]

def answer = apart([1, [2, 3]])
def apart((a, (b, c))) = [a, b, c]

def answer
  found = []
  two { |n| found << n }
  found
end
def two
  yield 1
  yield 2
end

def answer = two { |a, b| [a, b] } + two { |a| [a] } + two { [_1] } + two { [it] } + two { |*a| a }
def two = yield(1, 2)

def answer = one { |a, b| [a, b] } + one { |a| a } + one { _1 } + one { |*a| a }
def one = yield([1, 2])

def answer = [asks { 1 }, asks, asks(&nil)]
def asks = block_given?

def answer
  each_one([1, 2, 3]) { |n| return n * 10 if n == 2 }
  :none
end
def each_one(list, &block) = list.each(&block)

def answer = [each_one([1, 2, 3]) { |n| break n * 10 if n == 2 }, :after]
def each_one(list, &block) = list.each(&block)

def answer = [each_one([1, 2, 3]) { |n| next 5 if n == 2; n }, :after]
def each_one(list, &block) = list.map(&block)

def answer
  inner = [1, 2].map { |n| [3, 4].each { |m| break m * n if m > 3 } }
  [inner, outer]
end
def outer
  [1, 2].each { |n| [3, 4].each { |m| return [n, m] } }
end

def answer = [call_it(2) { |n| n + 1 }, call_it(2)]
def call_it(n, &block) = block ? block.call(n) : block

def answer = [1, 2, 3].map(&method(:double))
def double(n) = n * 2

def answer
  n = 0
  while true
    n += 1
    next if n < 3
    break if n > 5
  end
  n
end

def answer
  n = 0
  found = while n < 5
    n += 1
    break n if n == 3
  end
  [n, found]
end

def answer
  first, (second, *rest), last = 1, [2, 3, 4], 5
  *most, final = [1, 2, 3]
  one, two = 1
  [first, second, rest, last, most, final, one, two]
end

def answer
  @count = 0
  @a, @b = 1, 2
  count(3)
  [@count, @a, @b]
end
def count(n)
  return if n.zero?
  @count += 1
  count(n - 1)
end

def answer = walk([1, [2, [3]]], [])
def walk(list, found)
  list.each { |item| item.is_a?(Array) ? walk(item, found) : found << item }
  found
end

def answer = outer { |n| n + 1 }
def outer(&block) = middle(&block) * 2
def middle = yield(1) + yield(2)

def answer = [splat(*[1, 2]), splat(0, *%w[a b], 3)]
def splat(*all) = all

def answer
  seen = Hash.new { |hash, key| hash[key] = [] }
  %w[a bb c].each { |text| seen[text.size] << text }
  seen.to_a
end

def answer
  a = 1
  b = [1, 2].map { |n; a| a = n; a }
  [a, b]
end

def answer
  found = {}
  lists = [[:a, 1], [:b, 2], [:a, 3]]
  lists.each { |key, n| (found[key] ||= []) << n }
  counts = { a: 1 }
  counts[:a] += 4
  counts[:a] &&= counts[:a] * 2
  counts[:z] &&= 1
  list = [1, nil]
  list[1] ||= 5
  [found.to_a, counts.to_a, list, asked]
end
def asked
  @asked = 0
  hash = {}
  hash[ask] ||= 2
  [@asked, hash.to_a]
end
def ask = @asked += 1

def answer
  @seen = Set.new
  first = @seen.dup.to_a if false
  [note(1), note(2), note(1), @seen.to_a, first]
end
def note(n) = @seen.add?(n) ? :new : :old

def answer = [group(->(one) { one.size }), group(lambda { |one| one[0] })]
def group(by) = %w[ab b a].group_by(&by).to_a

def answer = %w[a bc].any?(->(one) { one.size > 1 })

def answer = [late(-> { 1 }), late(-> { next 2 })]
def late(what) = what.call

def answer = [
  begin
    1
  rescue StandardError
    2
  end, guarded
]
def guarded
  :fine
rescue ArgumentError
  :odd
end

class Point
  attr_reader :x
  attr_accessor :y
  def initialize(x, y = 0)
    @x = x
    @y = y
  end
  def ==(other) = other.is_a?(Point) && x == other.x
  def moved(by:) = self.class == Point ? Point.new(x + by, y) : nil
  def each
    yield x
    yield y
  end
  private
  def secret = 1
end
def answer
  point = Point.new(1)
  point.y = 5
  seen = []
  point.each { |one| seen << one }
  [point.x, point.y, point == Point.new(1, 7), point == 1, [point].include?(Point.new(2)), seen]
end

class Shape
  SIDES = 0
  def sides = SIDES
  def name = "shape with #{sides}"
end
class Square < Shape
  def initialize(size)
    @size = size
    super()
  end
  def sides = 4
  def name = "#{super} of #{@size}"
end
def answer = [Square.new(2).name, Shape.new.name, Square.new(1).is_a?(Shape), Shape.new.is_a?(Square)]

def answer = %i[one two].map { |name| public_send(name) }
def one = 1
def two = 2

def answer = [[1, 2, 3].inject { |a, b| a * 10 + b }, [].inject { |a, b| a + b }, [1].reduce(5) { |a, b| a - b }]

def answer = [{ a: 1 }, { b: 2 }, { a: 3 }].inject(&:merge).to_a

WORDS = %w[a b].freeze
def answer = [starts('a+b'), starts('ab'), made(/x/i).source, made('y').source]
def starts(word) = /^#{Regexp.escape(word)}\b/i.match?('A+b c')
def made(part) = /(#{part})-#{WORDS.first}/m

def answer
  list = %w[a b]
  [list.map! { |word| word.upcase }, list, list.map! { |word| word }]
end

def answer
  found = []
  'a1é22'.scan(/(?<word>\p{L})(?<number>\d+)|(?<number>x)/) do
    found << parts(Regexp.last_match)
  end
  found
end
def parts(match) = [match[:word], match[:number], match.begin(0), match.end(0)]

def answer = [both('%{a} %<b>s'), both('%-5d')]
def both(text)
  found = []
  text.scan(/%(?:\{(?<name>\w+)\}|<(?<name>\w+)>|(?<flags>-)?(?<width>\d+))/) { found << named(Regexp.last_match) }
  found
end
def named(match) = match[:name]

def answer = [remembered, remembered, nothing]
def remembered
  return @remembered if defined?(@remembered)
  @remembered = [1]
end
def nothing
  return @nothing if defined?(@nothing)
  @nothing = nil
end

def answer = [to_enum(:walk, [1, [2, [3]]]).count, to_enum(:walk, []).count]
def walk(list, &block)
  yield list if list.size > 1
  list.each { |item| item.is_a?(Array) ? walk(item, &block) : yield }
end

def answer = [ask('x'), ask(:y), last.call(1)]
def ask(value) = chosen(value).call(value)
def chosen(value) = value.is_a?(String) ? Shout : Wrap
def last = Wrap
module Shout
  def self.call(text) = "#{text.upcase}!"
end
module Wrap
  def self.call(value, by = 1) = [twice(value), by]
  def self.twice(value) = [value, value]
end

def answer
  found = []
  [1, 2, 3].each_cons(2).with_index(5) { |(a, b), n| found << [a, b, n] }
  [7, 8, 9].each_slice(2).with_index { |some, n| found << [some, n] }
  found
end

def answer = [grouped([1, 2, 3], by: method(:odd)).to_a, grouped([[1, 2], [3, 4]], by: method(:same)).to_a]
def grouped(list, by:) = list.group_by(&by)
def odd(n) = n != 2
def same(list) = list.size

def answer
  found = []
  kept = %w[a b].product([1, 2]) { |letter, n| found << "#{letter}#{n}" }
  [found, kept]
end
