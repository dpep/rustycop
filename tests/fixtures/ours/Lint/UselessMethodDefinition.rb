#--- {"source": "def a; super; end\ndef a(b); super; end\ndef a(b); super(b); end\ndef a(b); super(c); end\ndef a; super(); end\ndef a(b); super(); end\ndef a(b, &c); super(b, &c); end\ndef a(b); super { c }; end\ndef a(b = 1); super; end\ndef a(*); super; end\ndef a(...); super(...); end\ndef a(b:); super(b: b); end\ndef a(b:); super; end\ndef self.a; super; end\nprivate def a; super; end\nmemoize def a; super; end\nprivate_class_method def self.a; super; end\nx&.private def a; super; end\ndef a = super\ndef a; (super); end\ndef a; super; b; end\ndef a((b, c)); super; end\n"}
#--- {"source": "private def a\n  super\nend, :b\n"}
#--- {"source": "private(\n  def é\n    super # a\n  end\n)\n"}
#--- {"source": "x.private def a; super; end\n"}
