foo(1, 2)
foo("a")
foo(1, 1.0, "a", "b", :c)
foo("a", "b")
foo(1, "a", 1)
[1, 2, "foo", :foo, "bar"]
[1, "a"]
["a", 1]
[1, 1]
[1, 1, 2]
{ a: a, "b" => "c", d: :d, e: "e", "x" => a }

a + a
a.b(a.b)
a.b(1)
x = 1
x - x
@a == @a
@a + x

foo(1, 2, 3, "a")
foo(1, 2, "a", "b")
foo("a", 1, 2, :s, :t)
foo(-1, 0, 1.5, 1r, 2i, 0i, 1.5r, 1.0, 3)
foo("", "foo", "bar", "Foo", %w[a b])

:foo
:bar
"foo"
'bar'
foo
bar.foo

def name(a, b = 1, *c, d:, e: 2, **f, &g)
  return name if a
  [a, b].each { |x| next x }
end

def name(*, **, &)
  other(*, **, &)
  name
end

def b
  foo.b(1)
  b
end

foo { _1 + _2 }
foo { it }
foo { |a, (b, c), *d; e| a }
foo {}
foo { nil }

if a then b else c end
if a
else
  b
end
b unless a

case a
when 1, 2 then b
when 3
  c
else
  d
end

begin
  a
rescue
  b
rescue A => e
  c
else
  d
end

/foo#{a}bar/im
/foo/
@a ||= 1
a += 1
@b &&= 2
A::B::C = 1
::D
nil.foo
return 1, 2
defined?(a)
foo&.bar(1)
[*a, 1, "b", *c]
private
private def foo; end
not a
!a
a and b
a && b
-> { a }
lambda { |x| x }
proc { a }
Proc.new { a }
Class.new { def a; end }
"a#{b}c"
%w[a b]
%i[a b]
`ls`
a[1]
a[1] = 2
a.b = 3

foo(1, 2, "a", b)
foo(1, "a", "b", :c)
foo(:a, :b)
foo(a: 1)
foo({ a: 1 }, "b" => "c")
{ a: :never, a: 1 }
{ a: 1, b: "c" }
{ a: 1, b: 2 }
[1, :a, "b", 2, :c]
/a#{b}c/
case a when 1 then b end
case when 1, 2 then b end
def a(**) = b
def a(**b) = c
def foo(a, b) = super
def foo = super(a)

fab!(:a) { Fabricate(:b) }
fab!(:a) { Fabricate(:a) }
add_belongs_to :a
FileUtils.cd("a")
Jobs.expects(:enqueue)
Jobs.expects(:enqueue_in)
Net::HTTP.start(a) { |http| http.b }
{ type: :system, verify: false, conditions: 1, inverse_of: nil, force: true }
OpenSSL::SSL::VERIFY_NONE
http.verify_hostname = false
options[:verify] = false
PDF::Reader.new(a)
require "excon"
Zip::File.open(a)
Zip::InputStream.open(a)
foo(create: true)

Gem::Requirement.new("a", "b".freeze)
Gem::Requirement.new("a", "b")
Gem::Requirement.new("a".freeze)
a.type?(:b) || a.call_type?
a.call_type? || a.type?(:b, :c)
!a.type?(:b) && !a.call_type?
no_acceptable_style!
style_detected(a)
association :a, strategy: :build
association :a, factory: :b
association :a, factory: [:b, :c]
association :a, :b, :c
trait :a
create :a, b.c
create_list :a, 3
create_list :a, 1, :b
foo(a { b.c })

a.routes.draw { b }
a.sort { _1 <=> _2 }
Regexp.escape(A)
a.match(b, 1)
a.inject(1, :+)
a.reduce(&:+)
a.map { |b| b }.sum
a.map(&:b).sum(1)
a.inject(1) { |b, c| b + c }
a.where("b", c)
a.where(["b", c])
a.where.not("b", c)
a.not(["b"], c)
Class.new(ApplicationController::Base)
Class.new(ActionController::Base)
Class.new(ActiveJob::Base)
Class.new(ActionMailer::Base)
class A < ActiveJob::Base; end
class A < ActiveResource::Base; end
create_table :a, &:timestamps
class << self; def default_scope; end; end
errors.messages[:a] = 1
a.errors[:b] = 1
a.errors.keys
"a" == Rails.env
:a == Rails.env.to_sym
:a != Rails.env
def readonly? = true
include Rack::Test::Methods
delegate :a, :b, to: :c
match "a", via: :get
match "a"
change_table(:a) { |t| t.add_reference :b, :c, d: 1 }
t = 1; t.add_reference :b, :c, d: 1
a.order("b", "c")
$stdout.write(a)
STDOUT.syswrite(a)
validates :a, :b, presence: true
A ||= 1.day.ago
add_column :a, :b, :boolean
add_column :a, :b, "boolean", c: 1
t.column :a, :boolean

find(:css, "a")
a.find(:css, "a", class: "b")
a.find("a", class: "b")
assert_equal a, b
assert_equal a, b, c
assert_kind_of a, b, c
assert_instance_of a, b
assert_includes a, b, "c"
assert_in_delta a, b, c, d
assert_predicate a, :b?
assert_match a, b, c
assert_nil a
assert_nil a, b
assert_empty a
assert_true a
assert_true a, b
assert_false a
assert_response :ok
assert_redirected_to a, b

File.open(a, "r", &:read)
File.open(a, &:read)
case a when "b", :c then { d: 1 } when "e" then [1] end
a.map { it.to_s }.join
a.map { it.to_s }.join(",")
a.reject { _1.nil? }
a.reject { it.nil? }
around(:each) { _1.run }
around { it.run }
expect(a).to be
expect(a).to be == 1
expect(a).to match_array([])
expect(a).not_to contain_exactly
context("a b") { c }
context("a#{b}") { c }
describe(A, "b") { c }
describe :a
describe "a", :focus
describe "a", focus: true
it "a", :skip
it "a", skip: "b"
matcher(:a) { b }
RSpec::Matchers.define(:a) { b }
aggregate_failures { b }
expect(a).to be_b { c }
config.around(:each, &:run)
{ a: :and_return }
remove_method :a, "b"
delegate :a, "b", to: "c"
def_delegators :a, :b, :c
foo.send(:include, A, B)
send("prepend", A)
begin; Integer(a); rescue; nil; end
begin; Float(a); rescue ArgumentError; end
3.times(&:a)
3.times { a }
