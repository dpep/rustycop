#--- {"source": "class é::A; end\nclass ::B < C; end\nmodule D; end\nclass << self; end\nA = Class.new\n(class E; end)\nif a\n  class F; end\nend\n"}
#--- {"config": {"AllowedClasses": ["A"]}, "source": "class B::A; end\nclass C; end\nclass A; end\nmodule A; end\nmodule D; end\n"}
