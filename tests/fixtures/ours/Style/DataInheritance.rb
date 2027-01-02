#--- {"source": "class A < Data.define(:a); end\n", "ruby": "3.4"}
#--- {"source": "class A < Data.define :a\n  def b; end\nend\n", "ruby": "3.4"}
#--- {"source": "class A < Data.define(:a) { def b; end }\n  c\nend\n", "ruby": "3.4"}
#--- {"source": "class A < Data.define(:a) {\n  def b; end }\nend\n", "ruby": "3.4"}
#--- {"source": "class A < Data.define(:a) do |it| 1 end\nend\n", "ruby": "3.4"}
#--- {"source": "class A < Data.define { _1 }\nend\n", "ruby": "3.4"}
#--- {"source": "class A < ::Data.define\n  # a\nend\n", "ruby": "3.4"}
#--- {"source": "(class A < Data.define(:a); end).b\nclass A < Data.define(:a)\n  # a\nend.b\n", "ruby": "3.4"}
#--- {"source": "a = class A < Data.define(:a); end\n", "ruby": "3.4"}
#--- {"source": "class A < Data.define(:a)\n  B = 1\nend\nclass A < Data.new(:a); end\nclass A < B::Data.define; end\nclass A < Data&.define; end\n", "ruby": "3.4"}
#--- {"source": "module B\n  class A < Data.define *a ; end\nend\n", "ruby": "3.4"}
#--- {"source": "class A < Data.define; end if b\n", "ruby": "3.4"}
