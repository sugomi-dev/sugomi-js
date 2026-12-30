export class Report {
  static print() {
    return this.header();
  }

  private static header() {
    return "Report";
  }

  static unused() {
    return 1;
  }
}
