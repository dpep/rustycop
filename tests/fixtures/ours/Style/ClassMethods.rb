#--- {"source": "class A\n  def A.b; end\n  def B.c; end\n  def self.d; end\n  if e\n    def A.f; end\n  end\nend\nmodule A::B\n  def (A::B).c = 1\nend\nclass A\n  def A.b; end\nend\nclass É < A\n  a; def É.é(a) end\nend\nclass << A\n  def A.b; end\nend\n"}
#--- {"source": "module A\n  (def A.b; end; 1)\nend\n"}
