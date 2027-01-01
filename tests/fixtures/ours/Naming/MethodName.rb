#---
def aB; end
def self.aB; end
def a_b?; end
def aB=(x); end
def +(x); end
def `(x); end
def é; end
def A; end
class B
  class C; end
  def self.C; end
  def self.D; end
  def C; end
end
#---
define_method(:aB) { }
define_method "aB" do end
define_method(aB) { }
define_method(:+) { }
define_method
foo.define_singleton_method(:aB, b)
foo&.define_method(:aB)
Struct.new("Foo", :aB, "bC", c)
::Struct.new(:aB)
Foo::Struct.new(:aB)
Struct.new("Foo")
Data.define(:aB, :b_c, "cD")
Foo.define(:aB)
Foo.new(:aB)
alias_method :aB, :b
alias_method "aB", "b"
alias_method :aB
alias_method b, :aB
foo.alias_method :aB, :b
alias aB b
alias + b
alias $aB $b
alias :"c#{1}" b
#---
attr_reader :aB, :bC, :c
attr_accessor "aB"
attr_writer :a, b, :cD
attr :aB
self.attr_reader :aB
attr_reader
attr_reader(:aB)
attr_reader *a
#--- {"config": {"EnforcedStyle": "camelCase"}}
def a_b; end
def aB; end
def _aB!; end
def a_; end
attr_reader :a_b
#--- {"config": {"AllowedPatterns": ["^on"], "ForbiddenIdentifiers": ["foo", "on_x", "+"], "ForbiddenPatterns": ["_at$"]}}
def onX; end
def on_x; end
def foo; end
def self.foo; end
def +(x); end
def x_at; end
define_method(:foo) { }
define_method(:+) { }
define_method(:onX) { }
attr_reader :foo, :bar
attr_reader :foo, bar
attr_reader :onX
alias foo bar
alias_method :foo, :bar
Struct.new(:foo, :onX)
