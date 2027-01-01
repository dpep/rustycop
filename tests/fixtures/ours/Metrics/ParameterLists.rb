#--- {"config":{"Max":1,"MaxOptionalParameters":1,"CountKeywordArgs":true}}
def é(a, b: 1); end
def self.c(a = 1, b = 2); end
a { |b, c| }
a { |b; c| }
a { |b, &c| }
-> (a, b) { }
a.lambda { |b, c| }
a.proc { |b, c| }
proc { |b, c| }
Proc.new { |b, c| }
#--- {"config":{"Max":1,"MaxOptionalParameters":3,"CountKeywordArgs":false}}
def é(a, b:, c: 1, **d); end
def e(a, b:, c: 1); end
#--- {"config":{"Max":1,"MaxOptionalParameters":0,"CountKeywordArgs":true},"why":"The members of a struct."}
Struct.new(:a) do
  def initialize(a, b = 1); end
end
::Data.define(:a) do
  def initialize(a, b); end
  def c(a, b); end
end
Data.define(:a) { def initialize(a, b); end }
Data.new(:a) { def initialize(a, b); end }
Struct.new(:a) { |s| def initialize(a, b); end }
Struct.new(:a) { def self.initialize(a, b); end }
Foo.new(:a) { def initialize(a, b); end }
Struct.new(:a) { def b(c, d); end }
#--- {"why": "A limit may be written with a fraction.", "config": {"Max": 2.5, "MaxOptionalParameters": 1.5}, "source": "def a(b, c, d); end\ndef a(b, c); end\ndef a(b = 1, c = 2); end\n"}
