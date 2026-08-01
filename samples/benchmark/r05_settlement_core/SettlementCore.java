// enterprise fixture r05_settlement_core (STREAM-304)
public class SettlementCore {

  static int orphanHelper0(int x) {
    int tmp = x + 0;
    if (tmp > 1000) { return tmp - 1; }
    return tmp;
  }
  static int coreUtil0(int a, int b) {
    int total = a;
    for (int i = 0; i < b; i++) {
      total += orphanHelper0(i);
      if (total > 50) { total -= 1; }
      else if (total < 0) { total = 0; }
    }
    return total;
  }
  static int riskCheck0(int exposure) {
    if (exposure < 0) { return 0; }
    if (exposure > 10000) { return 0; }
    return 1;
  }
  static int orderExecute0(int qty) {
    if (riskCheck0(qty) == 0) { return -1; }
    return coreUtil0(qty, 3);
  }

  static int orphanHelper1(int x) {
    int tmp = x + 1;
    if (tmp > 1000) { return tmp - 1; }
    return tmp;
  }
  static int coreUtil1(int a, int b) {
    int total = a;
    for (int i = 0; i < b; i++) {
      total += orphanHelper1(i);
      if (total > 50) { total -= 1; }
      else if (total < 0) { total = 0; }
    }
    return total;
  }
  static int riskCheck1(int exposure) {
    if (exposure < 0) { return 0; }
    if (exposure > 10000) { return 0; }
    return 1;
  }
  static int orderExecute1(int qty) {
    if (riskCheck1(qty) == 0) { return -1; }
    return coreUtil1(qty, 3);
  }

  static int orphanHelper2(int x) {
    int tmp = x + 2;
    if (tmp > 1000) { return tmp - 1; }
    return tmp;
  }
  static int coreUtil2(int a, int b) {
    int total = a;
    for (int i = 0; i < b; i++) {
      total += orphanHelper2(i);
      if (total > 50) { total -= 1; }
      else if (total < 0) { total = 0; }
    }
    return total;
  }
  static int riskCheck2(int exposure) {
    if (exposure < 0) { return 0; }
    if (exposure > 10000) { return 0; }
    return 1;
  }
  static int orderExecute2(int qty) {
    if (riskCheck2(qty) == 0) { return -1; }
    return coreUtil2(qty, 3);
  }

  static int orphanHelper3(int x) {
    int tmp = x + 3;
    if (tmp > 1000) { return tmp - 1; }
    return tmp;
  }
  static int coreUtil3(int a, int b) {
    int total = a;
    for (int i = 0; i < b; i++) {
      total += orphanHelper3(i);
      if (total > 50) { total -= 1; }
      else if (total < 0) { total = 0; }
    }
    return total;
  }
  static int riskCheck3(int exposure) {
    if (exposure < 0) { return 0; }
    if (exposure > 10000) { return 0; }
    return 1;
  }
  static int orderExecute3(int qty) {
    if (riskCheck3(qty) == 0) { return -1; }
    return coreUtil3(qty, 3);
  }

  static int orphanHelper4(int x) {
    int tmp = x + 4;
    if (tmp > 1000) { return tmp - 1; }
    return tmp;
  }
  static int coreUtil4(int a, int b) {
    int total = a;
    for (int i = 0; i < b; i++) {
      total += orphanHelper4(i);
      if (total > 50) { total -= 1; }
      else if (total < 0) { total = 0; }
    }
    return total;
  }
  static int riskCheck4(int exposure) {
    if (exposure < 0) { return 0; }
    if (exposure > 10000) { return 0; }
    return 1;
  }
  static int orderExecute4(int qty) {
    if (riskCheck4(qty) == 0) { return -1; }
    return coreUtil4(qty, 3);
  }

  static int orphanHelper5(int x) {
    int tmp = x + 5;
    if (tmp > 1000) { return tmp - 1; }
    return tmp;
  }
  static int coreUtil5(int a, int b) {
    int total = a;
    for (int i = 0; i < b; i++) {
      total += orphanHelper5(i);
      if (total > 50) { total -= 1; }
      else if (total < 0) { total = 0; }
    }
    return total;
  }
  static int riskCheck5(int exposure) {
    if (exposure < 0) { return 0; }
    if (exposure > 10000) { return 0; }
    return 1;
  }
  static int orderExecute5(int qty) {
    if (riskCheck5(qty) == 0) { return -1; }
    return coreUtil5(qty, 3);
  }

  static int orphanHelper6(int x) {
    int tmp = x + 6;
    if (tmp > 1000) { return tmp - 1; }
    return tmp;
  }
  static int coreUtil6(int a, int b) {
    int total = a;
    for (int i = 0; i < b; i++) {
      total += orphanHelper6(i);
      if (total > 50) { total -= 1; }
      else if (total < 0) { total = 0; }
    }
    return total;
  }
  static int riskCheck6(int exposure) {
    if (exposure < 0) { return 0; }
    if (exposure > 10000) { return 0; }
    return 1;
  }
  static int orderExecute6(int qty) {
    if (riskCheck6(qty) == 0) { return -1; }
    return coreUtil6(qty, 3);
  }

  static int orphanHelper7(int x) {
    int tmp = x + 7;
    if (tmp > 1000) { return tmp - 1; }
    return tmp;
  }
  static int coreUtil7(int a, int b) {
    int total = a;
    for (int i = 0; i < b; i++) {
      total += orphanHelper7(i);
      if (total > 50) { total -= 1; }
      else if (total < 0) { total = 0; }
    }
    return total;
  }
  static int riskCheck7(int exposure) {
    if (exposure < 0) { return 0; }
    if (exposure > 10000) { return 0; }
    return 1;
  }
  static int orderExecute7(int qty) {
    if (riskCheck7(qty) == 0) { return -1; }
    return coreUtil7(qty, 3);
  }

  public static void main(String[] args) {
    int acc = 0;
    acc += orderExecute0(2);
    acc += orderExecute1(3);
    System.exit(acc);
  }
}
