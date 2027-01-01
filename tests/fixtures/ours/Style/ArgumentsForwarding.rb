#--- {"ruby": "2.7", "source": "def a(*args, **opts, &block)\n  b(*args, **opts, &block)\n  self[1] = *args\n  c { d(*args, **opts, &block) }\n  _1\nend\n"}
#--- {"ruby": "2.7", "source": "def a(é = 1, *args, **opts, &block) b.é(1, *args, **opts, &block) end\ndef self.a(*args, &block) super(*args, &block) end\ndef a *args, **opts, &block\n  yield *args, **opts\n  b(*args, **opts, &block)\nend\n"}
#--- {"ruby": "3.0", "source": "def a(*args, **opts, &block)\n  b(*args, **opts, &block)\n  self[1] = *args\n  c { d(*args, **opts, &block) }\n  _1\nend\n"}
#--- {"ruby": "3.0", "source": "def a(é = 1, *args, **opts, &block) = b.é(1, *args, **opts, &block)\ndef self.a(*args, &block) super(*args, &block) end\ndef a *args, **opts, &block\n  yield *args, **opts\n  b(*args, **opts, &block)\nend\n"}
#--- {"ruby": "3.1", "source": "def a(*args, **opts, &block)\n  b(*args, **opts, &block)\n  self[1] = *args\n  c { d(*args, **opts, &block) }\n  _1\nend\n"}
#--- {"ruby": "3.1", "source": "def a(é = 1, *args, **opts, &block) = b.é(1, *args, **opts, &block)\ndef self.a(*args, &block) super(*args, &block) end\ndef a *args, **opts, &block\n  yield *args, **opts\n  b(*args, **opts, &block)\nend\n"}
#--- {"ruby": "3.2", "source": "def a(*args, **opts, &block)\n  b(*args, **opts, &block)\n  self[1] = *args\n  c { d(*args, **opts, &block) }\n  _1\nend\n"}
#--- {"ruby": "3.2", "source": "def a(é = 1, *args, **opts, &block) = b.é(1, *args, **opts, &block)\ndef self.a(*args, &block) super(*args, &block) end\ndef a *args, **opts, &block\n  yield *args, **opts\n  b(*args, **opts, &block)\nend\n"}
#--- {"ruby": "3.3", "source": "def a(*args, **opts, &block)\n  b(*args, **opts, &block)\n  self[1] = *args\n  c { d(*args, **opts, &block) }\n  _1\nend\n"}
#--- {"ruby": "3.3", "source": "def a(é = 1, *args, **opts, &block) = b.é(1, *args, **opts, &block)\ndef self.a(*args, &block) super(*args, &block) end\ndef a *args, **opts, &block\n  yield *args, **opts\n  b(*args, **opts, &block)\nend\n"}
#--- {"ruby": "3.4", "source": "def a(*args, **opts, &block)\n  b(*args, **opts, &block)\n  self[1] = *args\n  c { d(*args, **opts, &block) }\n  _1\nend\n"}
#--- {"ruby": "3.4", "source": "def a(é = 1, *args, **opts, &block) = b.é(1, *args, **opts, &block)\ndef self.a(*args, &block) super(*args, &block) end\ndef a *args, **opts, &block\n  yield *args, **opts\n  b(*args, **opts, &block)\nend\n"}
#--- {"source": "def a(*, **, &)\n  b(*, **, &)\n  c&.d 1, *, **, &\n  super(*, **, &)\nend\ndef a(*, **opts, &block)\n  b(*, **opts, &block)\nend\ndef a(*args, **, &block)\n  b(*args, **, &block)\n  c { b(1) }\nend\n"}
#--- {"source": "def a(*args, **opts, &block)\n  args = b(*args, **opts, &block)\nend\ndef a(*args, **opts, &block)\n  b(*args, **opts, &block)\n  args = 1\nend\ndef a(*args, **opts, &block)\n  b(*args, c: 1, **opts, &block)\n  b(*args, **opts, &:c)\n  b(*args, *args, **opts, &block)\nend\ndef a(*args, **opts, &block)\n  b(*args, **opts) { }\nend\n"}
#--- {"config": {"AllowOnlyRestArgument": false}, "ruby": "3.1", "source": "def a(*args)\n  b(*args)\n  b(*args) { it }\nend\ndef a(**opts)\n  b **opts\nend\n"}
#--- {"config": {"AllowOnlyRestArgument": false, "UseAnonymousForwarding": false}, "source": "def a(*args)\n  b(*args)\nend\ndef a(*args, **opts)\n  b *args, **opts\nend\n"}
#--- {"others": {"Naming/BlockForwarding": {"Enabled": true, "EnforcedStyle": "explicit"}}, "source": "def a(*args, &block)\n  b(*args, &block)\nend\n"}
#--- {"source": "def a *args\n  b.<< *args\n  b.c = *args\n  b[*args]\n  b *args\n  b.+ *args\nend\n"}
#--- {"source": "def a(b, c = d*args)\n  e(*args)\nend\n"}
