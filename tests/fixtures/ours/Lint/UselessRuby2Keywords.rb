#--- {"source": "ruby2_keywords def a(*b); end\nruby2_keywords def a(b); end\nruby2_keywords def a(*b, c: 1); end\nruby2_keywords def a(*b, **c); end\nruby2_keywords def a; end\nruby2_keywords def self.a(b); end\nruby2_keywords\nruby2_keywords b\n"}
#--- {"source": "class A\n  def a(b); end\n  ruby2_keywords :a\n  def c(*b); end\n  ruby2_keywords :c, :a\n  define_method(:d) { |e| }\n  ruby2_keywords :d\n  define_method(:f) { _1 }\n  ruby2_keywords :f\n  define_method(:g) { }\n  ruby2_keywords(:g) if respond_to?(:ruby2_keywords, true)\n  define_method(:h, 1) { }\n  ruby2_keywords :h\n  define_method(:i) { |*j| }\n  ruby2_keywords :i\n  B.define_method(:j) { |k| }\n  b.ruby2_keywords :j\nend\n"}
#--- {"source": "def a(b); end\nclass C\n  ruby2_keywords :a\nend\n"}
#--- {"source": "ruby2_keywords :a\n"}
#--- {"source": "def a(b); end\nc { d { ruby2_keywords(:a) } }\nbegin\n  ruby2_keywords :a\nend\n"}
