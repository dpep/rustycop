def empty; end
def empty() end
def empty
end
def one(a) = a
def one = puts "a"
def self.one = 1 rescue 2
def many(a, (b, *c), d = 1, *e, f, g:, h: 2, **i, &j)
  1
  2
end
def bare a, b = 1
  a
end
def nokey(**nil) end
def (a).b; end
def A.b; end
def a.b=(c); end
def +(other); end
def !; end
def !@; end
def ~@; end
def ~; end
def -@; end
def []=(a, b); end
def `(a); end
def anonymous(*, **, &)
  other(*, **, &)
  [*]
  { ** }
  -> { other(*) }
end
def everything(...)
  other(...)
  other(1, ...)
end
def destructured((*), (a, (b, c)))
end
def rescued
  1
rescue
  2
rescue A, B => e
  3
rescue *LIST then 4
rescue => @error; 5
else
  6
ensure
  7
end
def ensured
ensure
  1
end
def empty_handler
rescue
ensure
end
def calls_super
  super
  super()
  super 1
  super(1) { 2 }
  super { 1 }
  super(&b)
  yield
  yield 1
  yield(1, 2)
  yield()
end
private def secret; end
class A; end
class A::B < C; 1; 2 end
class ::A < Struct.new(:a)
  def b; end
end
class << self; self end
module M; end
module M::N
  1
end
alias a b
alias :a :"b c"
alias $new $old
undef a, :b, :"c#{d}"
BEGIN { 1 }
END { 1; 2 }
begin; end
begin 1 end
begin 1; 2 end
begin
  1
rescue
  2
else
end
begin
  1; 2
rescue A
ensure
  3
end
begin
rescue A then 1
end
a = begin 1 end
a rescue b
a = b rescue c
a += b rescue c
(a; b) rescue c
