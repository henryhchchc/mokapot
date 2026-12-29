package org.mokapot.test;

import java.io.Closeable;

class Hierarchy {
  interface Left extends Closeable {}
  interface Right extends Closeable {}
  interface Both extends Left, Right {}

  abstract static class Base implements Both {}
  abstract static class Child extends Base {}
}
