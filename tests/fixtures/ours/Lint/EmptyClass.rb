#--- {"source": "class A; end\nclass B < C; end\nclass << a; end\nclass A\n  # b\nend\nclass A # c\nend\nclass A; end # d\n"}
#--- {"source": "class A; (); end\nclass A; nil; end\nClass.new\nmodule B; end\n"}
#--- {"source": "class A\n  # b\nend\nclass A # c\nend\nclass A; end # d\nclass A; end\nclass << a\n  # b\nend\nclass A\nend # e\n", "config": {"AllowComments": true}}
