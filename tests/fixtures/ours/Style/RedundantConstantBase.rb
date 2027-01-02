#--- {"source": "::A\n::A::B\n::A = 1\nclass ::A < ::B\n  ::C\nend\nmodule A\n  ::B\nend\nclass << ::A\n  ::B\nend\nclass A < B[::C]\n  def a = ::D\nend\nclass A < Struct.new(:a) { ::B }\nend\nmodule A\n  class B < ::C\n  end\nend\na = ->{ ::B }\n"}
#--- {"source": "::A\n", "others": {"Lint/ConstantResolution": {"Enabled": true}}}
