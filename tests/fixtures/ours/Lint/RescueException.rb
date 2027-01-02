#--- {"source": "begin\n  a\nrescue Exception, B => e\n  c\nrescue ::Exception\nrescue A::Exception\nrescue *Exception\nend\na rescue Exception\n"}
