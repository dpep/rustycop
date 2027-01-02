#--- {"source": "class A < Struct.new(:a)\n  def b; end\nend\nclass B < ::Struct.new :a, :b\n  def b; end\nend\nclass C < Struct.new(:a) { def b; end }\nend\nclass D < Struct.new(:a) do\n  def b; end\nend\nend\n"}
#--- {"source": "class A < Struct.new(:a); end\nclass B < Struct.new :a\nend\nclass C < Struct.new :a; end\nclass D < Struct.new\n  # a\nend\nclass E < Struct.new(:a) # b\n  foo\nend\n"}
#--- {"source": "class A < Struct.new(:a)\n  B = 1\nend\nclass A < Struct.new(:a)\n  class B; end\nend\nclass A < Foo::Struct.new(:a)\nend\nclass A < Struct.new(:a).foo\nend\nclass A < Struct.new(:a) { _1 }\nend\n"}
#--- {"source": "(class A < Struct.new :a; end).foo\nclass B < Struct.new(:a); end || b\nx = class C < Struct.new :a; end\nfoo(class D < Struct.new(:a); end)\n[class E < Struct.new(:a)\nend]\n"}
#--- {"source": "class A < Struct.new(:a) {\n  foo }\nend\nclass B < Struct.new(:a) {}\n  foo\nend\nclass C < Struct.new(:a) { |x| x }\nend\n"}
#--- {"source": "class A < Struct.new(:a)\n  # b\nend.foo\nclass A < Struct.new(:a)\n  # b\nend if c\n"}
