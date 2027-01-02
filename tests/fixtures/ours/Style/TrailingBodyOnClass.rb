#--- {"source": "class A < B; c; d\nend\nclass << self; a # b\nend\nclass A\n  b\nend\nx = class C; d\nend\n  class É; é; # a\n  end\n"}
#--- {"source": "class A; (b; c)\nend\nclass A;; b\nend\n"}
#--- {"source": "class A; b\nend\n", "config": {"IndentationWidth": 4}}
