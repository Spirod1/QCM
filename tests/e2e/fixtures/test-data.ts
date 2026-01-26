/**
 * Test data fixtures for E2E tests
 * Contains test users, exam data, and other test fixtures
 * 
 * NOTE: With unified login, users are created dynamically via setup or init script.
 * These users should be created before running tests (e.g., via init command with test credentials).
 */

export interface TestUser {
  username: string;
  email: string;
  password: string;
  studentId?: string;
  role: 'admin' | 'grader' | 'student';
}

export interface TestExam {
  title: string;
  description: string;
  duration: number; // minutes
  questions: TestQuestion[];
}

export interface TestQuestion {
  text: string;
  type: 'single' | 'multiple';
  choices: string[];
  correctAnswers: number[];
}

export interface TestCohort {
  name: string;
  description: string;
}

/**
 * Test users - these should be created via init script with --with-examples flag
 * or via the first-time setup flow before running E2E tests.
 * 
 * For E2E testing, create these users with:
 * .\scripts\init.ps1 -AdminUser admin -AdminPass admin123! -GraderUser grader -GraderPass grader123! -StudentUser student -StudentPass student123! -WithExamples
 */
export const TEST_USERS: Record<string, TestUser> = {
  admin: {
    username: 'admin',
    email: 'admin@example.com',
    password: 'admin123!',
    role: 'admin'
  },
  grader: {
    username: 'grader',
    email: 'grader@example.com',
    password: 'grader123!',
    role: 'grader'
  },
  student: {
    username: 'student',
    email: 'student@example.com',
    password: 'student123!',
    studentId: 'STU001',
    role: 'student'
  },
  student2: {
    username: 'student2',
    email: 'student2@example.com',
    password: 'student123!',
    studentId: 'STU002',
    role: 'student'
  }
};

/**
 * Sample exam for testing
 */
export const SAMPLE_EXAM: TestExam = {
  title: 'E2E Test Exam',
  description: 'Sample exam for end-to-end testing',
  duration: 30,
  questions: [
    {
      text: 'What is 2 + 2?',
      type: 'single',
      choices: ['2', '3', '4', '5'],
      correctAnswers: [2]
    },
    {
      text: 'Which of these are programming languages?',
      type: 'multiple',
      choices: ['JavaScript', 'HTML', 'Python', 'CSS'],
      correctAnswers: [0, 2]
    },
    {
      text: 'What is the capital of France?',
      type: 'single',
      choices: ['London', 'Berlin', 'Paris', 'Madrid'],
      correctAnswers: [2]
    }
  ]
};

/**
 * Sample QCM in JSON format for import testing
 */
export const SAMPLE_QCM_JSON = {
  title: 'Import Test QCM',
  description: 'Test QCM for import functionality',
  questions: [
    {
      text: 'Sample question 1',
      type: 'single_choice',
      choices: ['Option A', 'Option B', 'Option C'],
      correct: [1]
    },
    {
      text: 'Sample question 2',
      type: 'multiple_choice',
      choices: ['Option 1', 'Option 2', 'Option 3', 'Option 4'],
      correct: [0, 2]
    }
  ]
};

/**
 * Sample QCM in CSV format for import testing
 */
export const SAMPLE_QCM_CSV = `question,type,choice1,choice2,choice3,choice4,correct
"What is 1+1?",single,"1","2","3","4","2"
"Select even numbers",multiple,"1","2","3","4","2,4"`;

/**
 * Sample cohort for testing
 */
export const SAMPLE_COHORT: TestCohort = {
  name: 'E2E Test Cohort',
  description: 'Cohort created for E2E testing'
};

/**
 * Sample CSV for bulk member import
 */
export const SAMPLE_MEMBERS_CSV = `username,email,student_id,role
testuser1,test1@example.com,TEST001,student
testuser2,test2@example.com,TEST002,student
testuser3,test3@example.com,TEST003,student`;
